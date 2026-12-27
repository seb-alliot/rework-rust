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
use base_settings::SETTINGS;
use choices::{Lists, Offered, StaffAnswer, StaffServer, options, string};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use fields::{SPACES, TYPES};
use guild_staff_server as staff_server;
use guild_tickets as tickets;
use labels::{
    ANSWER_STYLES, BUTTON_STYLES, KIND_TABS, LOAD_MODES, MODES, OUT_OF_HOURS_MODES, OVERCLAIM,
    REMINDER_TARGETS, TRANSCRIPT_ENDS, approvals, embed_types,
};
use navigation::{NavItem, Space, script_texts, spaces_of};
use panel_templates::{PanelTemplate, panel_templates};
use saved_values::{named_picks, profiles_of, saved_values};
use support_hours::{Day, days_of};
use ticket_kinds::kinds_of;
use tools::{
    answers::route_answers::read_answer,
    discord::emojis::Emojis,
    forms::form_choices::Choice,
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

pub use questions::Question;
pub use ticket_kinds::{Kind, Profile};

#[derive(Default, Deserialize)]
pub struct Asked {
    section: Option<String>,
}

/// What `components/tickets/settings.html` shows.
#[derive(Serialize)]
pub struct Settings {
    /// The fields, as the form holds them: texts and switches.
    values: Map<String, Value>,
    /// The choices picked in each list, named.
    picks: HashMap<&'static str, Vec<Choice>>,
    /// The fields pointing to what the server no longer has.
    missing: Vec<&'static str>,
    channels: Vec<Choice>,
    categories: Vec<Choice>,
    roles: Vec<Choice>,
    kinds: Vec<Kind>,
    profiles: Vec<Profile>,
    staff_server: Option<StaffServer>,
    days: Vec<Day>,
    /// The server gave its key of AI: the automatic answer needs it.
    has_ai_key: bool,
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
    overclaim: Vec<Offered>,
    reminder_targets: Vec<Offered>,
    load_modes: Vec<Offered>,
    embed_types: Vec<Offered>,
    button_styles: Vec<Offered>,
    modes: Vec<Offered>,
    answer_styles: Vec<Offered>,
    kind_tabs: Vec<Offered>,
    approvals: Vec<Offered>,
    out_of_hours_modes: Vec<Offered>,
    transcript_ends: Vec<Offered>,
}

/// `None` when the bot doesn't answer.
pub async fn load(visit: &Visit, rights: &Rights, asked: Asked) -> Option<Settings> {
    let Extension(engine) = visit.engine();
    let (config, staff, places, roles, has_ai_key) = tokio::join!(
        read_answer::<Map<String, Value>>(tickets::setup::settings::read(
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
    let config = config?;
    let staff = staff.unwrap_or_default();
    let id = visit.guild_id();
    let tab = link_to(id, &format!("{PATH}/config"));
    let (channels, categories) = places.map_or((None, None), |places| {
        let categories = places
            .categories
            .into_iter()
            .map(|category| Choice {
                name: category.name.trim_start_matches("📁 ").to_string(),
                id: category.id,
            })
            .collect();
        (Some(places.channels), Some(categories))
    });
    let lists = Lists {
        channels: channels.as_deref(),
        categories: categories.as_deref(),
        roles: roles.as_deref(),
    };
    let opened = asked.section.is_some();
    let section = section_of(asked.section.as_deref());
    let mut values = saved_values(&config);
    let (picks, missing) = named_picks(&config, &lists, &mut values);
    let staff_server = staff.staff_guild_id.map(|staff_id| StaffServer {
        name: staff.staff_guild_name.unwrap_or(staff_id),
        categories: staff.categories,
    });
    let staff_categories = staff_server
        .as_ref()
        .map(|server| server.categories.as_slice());
    let kinds = kinds_of(&config, &lists, staff_categories);
    let profiles = profiles_of(&config);
    let has_ai_key = has_ai_key.unwrap_or_default();
    if !has_ai_key {
        values.insert("ticketAiAutoReplyEnabled".into(), Value::from(false));
    }
    let left = [("next", "{next}"), ("relative", "{relative}")];
    let slug = string(&config, "ticketWebSlug");
    let origin = &SETTINGS.dashboard_origin;
    let support = if slug.is_empty() { id } else { slug.as_str() };
    let spaces = spaces_of(&tab, section);
    Some(Settings {
        values,
        picks,
        missing,
        channels: channels.unwrap_or_default(),
        categories: categories.unwrap_or_default(),
        roles: roles.unwrap_or_default(),
        kinds,
        profiles,
        staff_server,
        days: days_of(&config),
        has_ai_key,
        panel_templates: panel_templates(),
        spaces,
        types_item: NavItem {
            id: TYPES,
            icon: "layers",
            label: text("e1_tickets_sec_types_title"),
            href: format!("{tab}?section={TYPES}"),
            active: section == TYPES,
        },
        section,
        opened,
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
        overclaim: options(OVERCLAIM),
        reminder_targets: options(REMINDER_TARGETS),
        load_modes: options(LOAD_MODES),
        embed_types: embed_types(),
        button_styles: options(BUTTON_STYLES),
        modes: options(MODES),
        answer_styles: options(ANSWER_STYLES),
        kind_tabs: options(KIND_TABS),
        approvals: approvals(),
        out_of_hours_modes: options(OUT_OF_HOURS_MODES),
        transcript_ends: options(TRANSCRIPT_ENDS),
    })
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
