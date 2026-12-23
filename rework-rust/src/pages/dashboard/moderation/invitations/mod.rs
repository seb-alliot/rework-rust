//! `/dashboard/{guild_id}/invitations/{tab}`, as `Invitations.svelte`: the
//! invitation links and what they brought, their provenances, the best
//! inviters and the suspended ones; the sheet of one link, as
//! `InviteDetailsModal.svelte`, opened by `?invite=` or at the old address
//! `/invitations/{code}`.
mod list;
mod saved;
mod sheet;
mod texts;

use runique::{axum::extract::rejection::PathRejection, prelude::*};

use self::{
    list::{Figures, Inviter, InvitesTab, SourcesTab, Suspended, Where},
    saved::{Listed, MemberOverview},
    sheet::{Opened, Sheet},
};
use crate::common::response::Failure;
use crate::guild::{analytics::members_overview, members::invitations};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        measures::CountedTab,
        member_visit::Visit,
        page_links::link_to,
        route_answers::{query_in, read_answer},
        shown_members::MemberFiles,
        translated_texts::{Texts, number, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/moderation/invitations.html";
const PATH: &str = "/invitations";
const MODULE: &str = "members";

/// The first is at the address of the page itself.
const TABS: [(&str, &str, &str); 4] = [
    ("invites", "iv_tab_invites", "mail-open"),
    ("sources", "iv_tab_sources", "tags"),
    ("top", "iv_tab_top", "crown"),
    ("suspensions", "iv_tab_suspensions", "user-x"),
];

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

/// The query of the address, as it came.
pub struct Asked(Vec<(String, String)>);

impl Asked {
    pub fn one(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
            .filter(|value| !value.is_empty())
    }

    /// The same address, `changes` set, or taken out when `None`.
    pub fn with(&self, here: &str, changes: &[(&str, Option<&str>)]) -> String {
        let kept = self
            .0
            .iter()
            .filter(|(name, _)| !changes.iter().any(|(key, _)| key == name))
            .cloned();
        let set = changes
            .iter()
            .filter_map(|(key, value)| Some(((*key).to_string(), (*value)?.to_string())));
        address(here, kept.chain(set))
    }

    /// The pairs of the address but `keys`.
    pub fn kept(&self, keys: &[&str]) -> Vec<(String, String)> {
        self.0
            .iter()
            .filter(|(name, _)| !keys.contains(&name.as_str()))
            .cloned()
            .collect()
    }

    /// The same address without `keys`.
    pub fn without(&self, here: &str, keys: &[&str]) -> String {
        address(
            here,
            self.0
                .iter()
                .filter(|(name, _)| !keys.contains(&name.as_str()))
                .cloned(),
        )
    }
}

fn address(here: &str, pairs: impl Iterator<Item = (String, String)>) -> String {
    let query: Vec<String> = pairs
        .map(|(key, value)| format!("{key}={}", urlencoding::encode(&value)))
        .collect();
    if query.is_empty() {
        here.to_string()
    } else {
        format!("{here}?{}", query.join("&"))
    }
}

/// What `pages/dashboard/moderation/invitations.html` shows.
#[derive(Serialize)]
struct InvitationsPage {
    is_off: bool,
    modules: String,
    tabs: Vec<CountedTab>,
    tab: &'static str,
    here: String,
    api: String,
    /// Moderates the invitations: suspends, purges, deletes, names.
    may_moderate: bool,
    /// The bot didn't answer.
    is_missing: bool,
    figures: Option<Figures>,
    invites: Option<InvitesTab>,
    sources: Option<SourcesTab>,
    top: Vec<Inviter>,
    suspended: Vec<Suspended>,
    sheet: Option<Sheet>,
    /// Said once a purge went through: `{purgedCount}` is read in the answer.
    purge_done: String,
    cascade_done: String,
    cascade_toast: String,
    source_saved: String,
    text: Texts,
}

pub async fn invitations(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    Query(asked): Query<Vec<(String, String)>>,
    visit: Visit,
) -> Result<Response, Failure> {
    let mut asked = Asked(asked);
    let in_path = in_path
        .ok()
        .and_then(|Path(InPath { tab })| tab)
        .unwrap_or_default();
    let Some((shell, state)) = page_frame::load(&engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let known = TABS
        .iter()
        .map(|(tab, ..)| *tab)
        .find(|tab| *tab == in_path);
    // `/invitations/{code}`, the old address of a sheet: the links, the sheet open.
    if known.is_none() && !in_path.is_empty() && asked.one("invite").is_none() {
        asked.0.push(("invite".to_string(), in_path.clone()));
    }
    let tab = known.unwrap_or("invites");
    let id = visit.guild_id();
    let page_address = link_to(id, PATH);
    let here = if tab == "invites" {
        page_address.clone()
    } else {
        format!("{page_address}/{tab}")
    };
    let access = visit.member.access;
    let may_moderate = access.can_moderate() || state.may_moderate(MODULE);
    let members = MemberFiles::of(&visit, &state);
    let zone = visit.timezone(&engine).await?;
    let (listed, overview) = tokio::join!(
        read_answer::<Listed>(invitations::read(visit.engine(), visit.member.clone())),
        async {
            if tab != "sources" {
                return None;
            }
            read_answer::<MemberOverview>(async {
                let month = query_in("/analytics/members/overview?period=30")?;
                members_overview::read(visit.engine(), visit.member.clone(), month).await
            })
            .await
        }
    );
    let api = format!("/api/dashboard/guilds/{id}");
    let at = Where {
        asked: &asked,
        api: &api,
        may_moderate,
        here: &here,
        members: &members,
        zone: &zone,
    };
    let sheet = match asked.one("invite") {
        Some(code) if is_invite_code(code) => Some(
            Sheet::ask(
                &visit,
                listed.as_ref(),
                &Opened {
                    code,
                    asked: &asked,
                    here: &here,
                    members: &members,
                    zone: &zone,
                },
            )
            .await,
        ),
        _ => None,
    };
    let mut page = InvitationsPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: Vec::new(),
        tab,
        here: here.clone(),
        api: api.clone(),
        may_moderate,
        is_missing: listed.is_none(),
        figures: None,
        invites: None,
        sources: None,
        top: Vec::new(),
        suspended: Vec::new(),
        sheet,
        purge_done: text_with("iv_purge_done", &[("count", "{purgedCount}")]),
        cascade_done: text_with("iv_cascade_done", &[("count", "{purgedCount}")]),
        cascade_toast: text_with(
            "iv_cascade_purge_toast",
            &[("count", "{cascade.purgedCount}")],
        ),
        source_saved: text_with("iv_source_saved", &[("name", "{invite.sourceLabel}")]),
        text: texts(texts::TEXTS),
    };
    let counts = listed.as_ref().map(|listed| {
        let invites = list::counted(listed);
        let sources = list::sources(&invites).len();
        let top = list::top_inviters(listed, &at).len();
        (invites.len(), sources, top, listed.suspended_inviters.len())
    });
    page.tabs = TABS
        .iter()
        .map(|(each, label, icon)| CountedTab {
            label: text(label),
            icon,
            href: if *each == "invites" {
                page_address.clone()
            } else {
                format!("{page_address}/{each}")
            },
            active: *each == tab,
            count: counts.map(|(invites, sources, top, suspended)| {
                number(match *each {
                    "invites" => invites,
                    "sources" => sources,
                    "top" => top,
                    _ => suspended,
                } as i64)
            }),
        })
        .collect();
    if let Some(listed) = &listed {
        let invites = list::counted(listed);
        let sources = list::sources(&invites);
        page.figures = Some(list::figures(listed, &invites, &sources));
        match tab {
            "sources" => {
                page.sources = Some(list::sources_tab(
                    &invites,
                    &sources,
                    listed.summary.total_joined,
                    overview.map(|overview| overview.tag),
                    &at,
                    may_moderate,
                ));
            }
            "top" => page.top = list::top_inviters(listed, &at),
            "suspensions" => page.suspended = list::suspended(listed, &at),
            _ => page.invites = Some(list::invites_tab(&invites, &at)),
        }
    }
    Ok(visit.show(TEMPLATE, &shell, "invitations", &page).await)
}

/// As the bot checks it: 2 to 20 letters, digits, `_` and `-`.
fn is_invite_code(code: &str) -> bool {
    (2..=20).contains(&code.len())
        && code
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_')
}
