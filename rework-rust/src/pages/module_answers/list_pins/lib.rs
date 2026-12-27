//! The doing lists something of another module is pinned in: a task, a
//! suggestion.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{layout::page_frame::Overview, visit::member_visit::Visit};
use guild_core::access::Own;
use guild_doing_lists as doing_lists;
use tools::{
    answers::route_answers::{path_of, path_with, read_answer},
    forms::{form_choices::Choice, menu_items::MenuItem},
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

const MODULE: &str = "doing_lists";
/// Every list takes them.
const TASKS: &str = "tasks";

/// The lists that take the elements of a module, and those already in them.
pub struct PinLists {
    known: Known,
    /// The module of the elements, as the bot names it.
    source: &'static str,
    guild_id: String,
}

/// `/doing-lists/for/{source}`, as the bot answers it.
#[derive(Deserialize)]
struct Known {
    lists: Vec<Choice>,
    items: Vec<Pinned>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pinned {
    id: String,
    list_id: String,
    source_id: Option<String>,
}

/// The menu of one element.
#[derive(Serialize)]
pub struct Pins {
    items: Vec<MenuItem>,
    /// `2 liste(s)`; `None` without any.
    count: Option<String>,
}

impl PinLists {
    /// `None` for who doesn't see the lists.
    pub async fn load(visit: &Visit, state: &Overview, source: &'static str) -> Option<Self> {
        let sees_all = visit.member.access.can_manage_settings();
        if state.is_off(MODULE) || !(sees_all || state.may_view(MODULE)) {
            return None;
        }
        Some(Self {
            known: read_answer::<Known>(async {
                doing_lists::read_for_source(
                    visit.engine(),
                    visit.member.clone(),
                    path_with("source", source)?,
                )
                .await
            })
            .await?,
            source,
            guild_id: visit.guild_id().to_string(),
        })
    }

    pub fn pins_of(&self, element: &str) -> Pins {
        let body = pinned_element(self.source, element).to_string();
        self.pins(element, |list, pinned| {
            let path = format!(
                "/api/dashboard/guilds/{}/doing-lists/{list}/items",
                self.guild_id
            );
            MenuItem {
                writes: match pinned {
                    Some(pin) => format!("DELETE {path}/{pin}"),
                    None => format!("POST {path}"),
                },
                body: body.clone(),
                ..MenuItem::default()
            }
        })
    }

    /// The same for a page that writes under `address`, with its form `form`:
    /// `{address}/{list}` pins the element, `{address}/{list}/{pin}/remove` takes it out.
    pub fn pins_sent(&self, element: &str, address: &str, form: &'static str) -> Pins {
        self.pins(element, |list, pinned| MenuItem {
            sends: match pinned {
                Some(pin) => format!("{address}/{list}/{pin}/remove"),
                None => format!("{address}/{list}"),
            },
            form,
            ..MenuItem::default()
        })
    }

    /// `writes`: what an item of the menu does, from the list and from the pin of the
    /// element in it.
    fn pins(&self, element: &str, writes: impl Fn(&str, Option<&str>) -> MenuItem) -> Pins {
        let Known { lists, items } = &self.known;
        let pinned = |list: &str| {
            items
                .iter()
                .find(|item| item.source_id.as_deref() == Some(element) && item.list_id == list)
                .map(|item| item.id.as_str())
        };
        let mut menu: Vec<_> = lists
            .iter()
            .map(|list| {
                let pin = pinned(&list.id);
                let (state, icon) = match pin {
                    Some(_) => ("dl_pin_in_list", "check"),
                    None => ("dl_pin_add", "plus"),
                };
                MenuItem {
                    label: list.name.clone(),
                    description: text(state),
                    icon,
                    ..writes(&list.id, pin)
                }
            })
            .collect();
        let count = lists
            .iter()
            .filter(|list| pinned(&list.id).is_some())
            .count();
        menu.push(MenuItem {
            label: text("dl_pin_manage"),
            description: if lists.is_empty() {
                text(if self.source == TASKS {
                    "dl_pin_no_list"
                } else {
                    "dl_pin_none_linked"
                })
            } else {
                String::new()
            },
            icon: "list-checks",
            href: link_to(&self.guild_id, "/doing-lists"),
            ..MenuItem::default()
        });
        Pins {
            items: menu,
            count: (count > 0).then(|| text_with("dl_pin_count", &[("count", &count.to_string())])),
        }
    }
}

/// What the route of the lists reads.
fn pinned_element(source: &str, element: &str) -> Value {
    json!({ "sourceModule": source, "sourceId": element })
}

/// Pins the element `element` of the module `source` in the list `list_id`.
pub async fn pin(
    visit: &Visit,
    list_id: &str,
    source: &str,
    element: &str,
) -> Result<Response, Failure> {
    let list = path_with("list_id", list_id)?;
    let body = JsonBody(pinned_element(source, element));
    doing_lists::cards::add(visit.engine(), Own(visit.member.clone()), list, body).await
}

/// Takes the pin `pin_id` out of the list `list_id`.
pub async fn unpin(visit: &Visit, list_id: &str, pin_id: &str) -> Result<Response, Failure> {
    let pin = path_of(json!({ "list_id": list_id, "item_id": pin_id }))?;
    doing_lists::cards::remove(visit.engine(), Own(visit.member.clone()), pin).await
}
