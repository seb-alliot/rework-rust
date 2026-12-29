//! The settings of the tickets: one section at a time, beside the list of them,
//! under what a member still lacks to open one. The route puts back the usual
//! value of each field it isn't sent: the form sends them all.
mod choices;
mod fields;
mod labels;
mod navigation;
mod panel_templates;
mod questions;
mod saved_values;
mod support_hours;
mod ticket_kinds;

use runique::prelude::{
    serde_json::{Map, Value},
    *,
};

use super::{PATH, Rights};
use base_web::custom_domain::dashboard_url;
use choices::{Field, Fields, Lists, Picks, StaffAnswer, StaffServer, string};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use fields::{SPACES, TYPES};
use guild_staff_server as staff_server;
use guild_tickets::{self as tickets, formulaires::MOST_SLOTS_A_DAY};
use labels::Offers;
use navigation::{NavItem, Space, script_texts, spaces_of};
use panel_templates::{PanelTemplate, panel_templates};
use saved_values::{named_picks, profiles_of, saved_values};
use support_hours::{Day, days_of};
use ticket_kinds::{Saved, kinds_of};
use tools::{
    answers::route_answers::read_answer,
    discord::emojis::Emojis,
    forms::form_choices::Choice,
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

pub use questions::Question;
pub use ticket_kinds::{Kind, Profile, copy_of, new_kind};

#[derive(Default, Deserialize)]
pub struct Asked {
    section: Option<String>,
}

/// What `components/tickets/settings.html` shows.
#[derive(Serialize)]
pub struct Settings<'a> {
    /// The fields, as the form holds them: texts and switches.
    values: Fields<'a>,
    /// The choices picked in each list, named.
    picks: Picks<'a>,
    /// The fields pointing to what the server no longer has.
    missing: Vec<&'static str>,
    channels: &'a [Choice],
    categories: &'a [Choice],
    roles: &'a [Choice],
    kinds: Vec<Kind<'a>>,
    profiles: Vec<Profile<'a>>,
    staff_server: Option<StaffServer<'a>>,
    days: Vec<Day<'a>>,
    most_slots_a_day: usize,
    /// Where the hours the staff is free are read.
    hours_of_staff: String,
    /// The server gave its key of AI: the automatic answer needs it.
    has_ai_key: bool,
    /// Where that key is chosen.
    ai_features: String,
    panel_templates: Vec<PanelTemplate>,
    spaces: Vec<Space>,
    types_item: NavItem,
    section: &'static str,
    /// A section was asked for: a phone shows it rather than the list.
    opened: bool,
    question_number: String,
    /// Its address, without a section.
    tab: String,
    web_link: String,
    hook_url: String,
    may_save: bool,
    may_import: bool,
    emojis: Emojis,
    /// What the script writes, its `{…}` filled there.
    script_texts: String,
    welcome_title_placeholder: String,
    welcome_desc_placeholder: String,
    welcome_footer_placeholder: String,
    inactivity_placeholder: String,
    hours_message_hint: String,
    hours_message_placeholder: String,
    #[serde(flatten)]
    offers: Offers,
}

/// What the bot answered.
pub struct Answers {
    config: Map<String, Value>,
    staff: StaffAnswer,
    /// The lists of the server, `None` when Discord didn't answer.
    channels: Option<Vec<Choice>>,
    categories: Option<Vec<Choice>>,
    roles: Option<Vec<Choice>>,
    has_ai_key: bool,
}

impl Answers {
    /// `None` when the bot doesn't answer.
    pub async fn read(visit: &Visit) -> Option<Self> {
        let Extension(engine) = visit.engine();
        let (config, staff, places, roles, has_ai_key) = tokio::join!(
            read_answer(tickets::setup::settings::read(
                visit.engine(),
                visit.member.clone()
            )),
            read_answer::<StaffAnswer>(staff_server::channels::read(
                visit.engine(),
                visit.member.clone()
            )),
            server_choices::places(visit),
            server_choices::roles(visit),
            tickets::setup::change_settings::has_ai_key(&engine.db, visit.guild_id()),
        );
        let (channels, categories) = places
            .map(|places| {
                let categories = places.categories.into_iter().map(|category| Choice {
                    name: category.name.trim_start_matches("📁 ").to_string(),
                    id: category.id,
                });
                (places.channels, categories.collect())
            })
            .unzip();
        Some(Self {
            config: config?,
            staff: staff.unwrap_or_default(),
            channels,
            categories,
            roles,
            has_ai_key: has_ai_key.unwrap_or_default(),
        })
    }

    fn staff_server(&self) -> Option<StaffServer<'_>> {
        let id = self.staff.staff_guild_id.as_deref()?;
        Some(StaffServer {
            name: self.staff.staff_guild_name.as_deref().unwrap_or(id),
            categories: &self.staff.categories,
        })
    }

    fn lists(&self) -> Lists<'_> {
        Lists {
            channels: self.channels.as_deref(),
            categories: self.categories.as_deref(),
            roles: self.roles.as_deref(),
            staff_categories: self.staff_server().map(|server| server.categories),
        }
    }

    /// The line `at` of the kinds, as `saved` in it.
    pub fn kind_at<'a>(&'a self, at: usize, saved: &'a Map<String, Value>) -> Kind<'a> {
        let lists = Lists {
            channels: Some(self.channels.as_deref().unwrap_or_default()),
            categories: Some(self.categories.as_deref().unwrap_or_default()),
            roles: Some(self.roles.as_deref().unwrap_or_default()),
            ..self.lists()
        };
        Kind::of(at, Saved::Own(saved), lists)
    }

    /// The same, just asked for: its window opens.
    pub fn new_kind_at<'a>(&'a self, at: usize, saved: &'a Map<String, Value>) -> Kind<'a> {
        let mut kind = self.kind_at(at, saved);
        kind.is_new = true;
        kind
    }

    pub fn shown(&self, visit: &Visit, rights: &Rights, asked: &Asked) -> Settings<'_> {
        let (id, config) = (visit.guild_id(), &self.config);
        let tab = link_to(id, &format!("{PATH}/config"));
        let section = section_of(asked.section.as_deref());
        let mut values = saved_values(config);
        let (picks, missing) = named_picks(config, self.lists(), &mut values);
        if !self.has_ai_key {
            values.insert("ticketAiAutoReplyEnabled", Field::Switch(false));
        }
        let left = [("next", "{next}"), ("relative", "{relative}")];
        let slug = string(config, "ticketWebSlug");
        let origin = dashboard_url();
        let support = if slug.is_empty() { id } else { slug };
        Settings {
            values,
            picks,
            missing,
            channels: self.channels.as_deref().unwrap_or_default(),
            categories: self.categories.as_deref().unwrap_or_default(),
            roles: self.roles.as_deref().unwrap_or_default(),
            kinds: kinds_of(config, self.lists()),
            profiles: profiles_of(config),
            staff_server: self.staff_server(),
            days: days_of(config),
            most_slots_a_day: MOST_SLOTS_A_DAY,
            hours_of_staff: format!("/api/dashboard/guilds/{id}/tickets/support-hours-auto"),
            has_ai_key: self.has_ai_key,
            ai_features: link_to(id, "/ai-features"),
            panel_templates: panel_templates(),
            spaces: spaces_of(&tab, section),
            types_item: NavItem {
                id: TYPES,
                icon: "layers",
                label: text("e1_tickets_sec_types_title"),
                href: format!("{tab}?section={TYPES}"),
                active: section == TYPES,
            },
            section,
            opened: asked.section.is_some(),
            question_number: text_with("e1_tickets_question_number", &[("index", "{n}")]),
            web_link: format!("{origin}/support/{support}"),
            hook_url: format!("{origin}/api/public/tickets/{id}/inbound-email"),
            tab,
            may_save: rights.manages,
            may_import: rights.manages,
            emojis: Emojis::of(id),
            script_texts: script_texts(),
            welcome_title_placeholder: text_with(
                "e1_tickets_welcome_title_ph",
                &[("type_label", "{type_label}")],
            ),
            welcome_desc_placeholder: text_with(
                "e1_tickets_welcome_desc_ph",
                &[("user", "{user}"), ("staff_mention", "{staff_mention}")],
            ),
            welcome_footer_placeholder: text_with(
                "e1_tickets_welcome_footer_ph",
                &[("ticket_id", "{ticket_id}")],
            ),
            inactivity_placeholder: text_with("e1_tickets_inactivity_ph", &[("user", "{user}")]),
            hours_message_hint: text_with("tkh_message_desc", &left),
            hours_message_placeholder: text_with("tkh_message_ph", &left),
            offers: Offers::all(),
        }
    }
}

/// The section asked for, the channels otherwise.
fn section_of(asked: Option<&str>) -> &'static str {
    asked
        .and_then(|asked| {
            SPACES
                .iter()
                .flat_map(|(_, _, items)| items.iter().map(|(id, ..)| *id))
                .chain([TYPES])
                .find(|id| *id == asked)
        })
        .unwrap_or("channels")
}
