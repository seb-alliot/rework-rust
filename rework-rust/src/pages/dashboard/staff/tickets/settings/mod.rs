//! The settings of the tickets: one section at a time, beside the list of them,
//! under what a member still lacks to open one. The route puts back the usual
//! value of each field it isn't sent: the form sends them all.
mod choices;
mod fields;
mod navigation;
mod questions;
mod ticket_kinds;

use runique::prelude::{
    serde_json::{Map, Value},
    *,
};

use super::{PATH, Rights};
use base::settings::SETTINGS;
use choices::{
    Lists, Offered, StaffAnswer, StaffServer, is_gone, options, picked_choices, string, strings,
};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use fields::{NAMED, NUMBERS, SPACES, SWITCHES, TEXTS, TYPES};
use guild_staff_server as staff_server;
use guild_tickets as tickets;
use navigation::{NavItem, Space, script_texts};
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

type Labels = &'static [(&'static str, &'static str)];

const OVERCLAIM: Labels = &[
    ("ANY", "e1_tickets_overclaim_any"),
    ("SUPERIOR_OR_EQUAL", "e1_tickets_overclaim_superior"),
];

const REMINDER_TARGETS: Labels = &[
    ("TICKET", "e1_tickets_staff_reminder_target_ticket"),
    ("DASHBOARD", "e1_tickets_staff_reminder_target_dashboard"),
    ("CHANNEL", "e1_tickets_staff_reminder_target_channel"),
];

const LOAD_MODES: Labels = &[
    ("OFF", "tq_load_off"),
    ("WARN", "tq_load_warn"),
    ("BLOCK", "tq_load_block"),
];

const BUTTON_STYLES: Labels = &[
    ("PRIMARY", "e1_tickets_style_primary"),
    ("SECONDARY", "e1_tickets_style_secondary"),
    ("SUCCESS", "e1_tickets_style_success"),
    ("DANGER", "e1_tickets_style_danger"),
];

const MODES: Labels = &[
    ("", "e1_tickets_mode_default"),
    ("CHANNEL", "e1_tickets_mode_channel_opt"),
    ("DM", "e1_tickets_mode_dm_opt"),
    ("THREAD", "e1_tickets_mode_thread_opt"),
];

const ANSWER_STYLES: Labels = &[
    ("SHORT", "e1_tickets_answer_short"),
    ("PARAGRAPH", "e1_tickets_answer_paragraph"),
    ("SELECT", "e1_tickets_answer_select"),
    ("RADIO", "e1_tickets_answer_radio"),
    ("FILE", "e1_tickets_answer_file"),
];

const KIND_TABS: Labels = &[
    ("general", "tkc2_type_tab_general"),
    ("access", "tkc2_type_tab_access"),
    ("message", "tkc2_type_tab_message"),
    ("form", "tkc2_type_tab_form"),
    ("rules", "tkc2_type_tab_rules"),
];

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
    overclaim: Vec<Offered>,
    reminder_targets: Vec<Offered>,
    load_modes: Vec<Offered>,
    embed_types: Vec<Offered>,
    button_styles: Vec<Offered>,
    modes: Vec<Offered>,
    answer_styles: Vec<Offered>,
    kind_tabs: Vec<Offered>,
}

/// `None` when the bot doesn't answer.
pub async fn load(visit: &Visit, rights: &Rights, asked: Asked) -> Option<Settings> {
    let (config, staff, places, roles) = tokio::join!(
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
        overclaim: options(OVERCLAIM),
        reminder_targets: options(REMINDER_TARGETS),
        load_modes: options(LOAD_MODES),
        embed_types: embed_types(),
        button_styles: options(BUTTON_STYLES),
        modes: options(MODES),
        answer_styles: options(ANSWER_STYLES),
        kind_tabs: options(KIND_TABS),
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

/// The texts, switches and numbers saved, or what they are at first.
fn saved_values(config: &Map<String, Value>) -> Map<String, Value> {
    let mut values = Map::new();
    for name in TEXTS {
        values.insert(name.into(), Value::from(string(config, name)));
    }
    for (name, usual) in NAMED {
        let saved = string(config, name);
        values.insert(
            name.into(),
            Value::from(if saved.is_empty() {
                usual.to_string()
            } else {
                saved
            }),
        );
    }
    let embed_type = if string(config, "ticketEmbedType") == "DROPDOWN" {
        "DROPDOWN"
    } else {
        "BUTTONS"
    };
    values.insert("ticketEmbedType".into(), Value::from(embed_type));
    for (name, usual) in SWITCHES {
        let on = config.get(name).and_then(Value::as_bool).unwrap_or(usual);
        values.insert(name.into(), Value::from(on));
    }
    for (name, usual) in NUMBERS {
        let saved = config.get(name).and_then(Value::as_f64);
        let shown = saved
            .map(|number| number.to_string())
            .or(usual.map(|number| number.to_string()))
            .unwrap_or_default();
        values.insert(name.into(), Value::from(shown));
    }
    values
}

/// The choices picked in each list, and the fields whose choice is gone.
fn named_picks(
    config: &Map<String, Value>,
    lists: &Lists<'_>,
    values: &mut Map<String, Value>,
) -> (HashMap<&'static str, Vec<Choice>>, Vec<&'static str>) {
    let mut picks = HashMap::new();
    let mut missing = Vec::new();
    for (name, list) in [
        ("ticketCategoryId", lists.categories),
        ("ticketChannelId", lists.channels),
        ("ticketLogChannelId", lists.channels),
        ("ticketDmRelayChannelId", lists.channels),
        ("ticketStaffRoleId", lists.roles),
        ("ticketApprovalChannelId", lists.channels),
        ("ticketSatisfactionLogChannelId", lists.channels),
        ("ticketArchiveCategoryId", lists.categories),
    ] {
        let saved = string(config, name);
        if is_gone(&saved, list) {
            missing.push(name);
        }
        picks.insert(name, picked_choices(&[saved], list));
    }
    for name in [
        "ticketStaffRoleIds",
        "ticketSupervisorRoleIds",
        "ticketPingRoleIds",
        "ticketQuotaStaffLoadBypassRoleIds",
    ] {
        let ids = strings(config, name);
        picks.insert(name, picked_choices(&ids, lists.roles));
        values.insert(name.into(), Value::from(ids));
    }
    (picks, missing)
}

fn profiles_of(config: &Map<String, Value>) -> Vec<Profile> {
    config
        .get("ticketReplyProfiles")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_object)
        .enumerate()
        .map(|(at, profile)| Profile {
            at,
            id: string(profile, "id"),
            name: string(profile, "name"),
            avatar_url: string(profile, "avatarUrl"),
        })
        .collect()
}

fn spaces_of(tab: &str, section: &str) -> Vec<Space> {
    SPACES
        .iter()
        .map(|&(key, label, items)| Space {
            key,
            label: text(label),
            is_current: items.iter().any(|(each, ..)| *each == section),
            items: items
                .iter()
                .map(|&(each, icon, label)| NavItem {
                    id: each,
                    icon,
                    label: text(label),
                    href: format!("{tab}?section={each}"),
                    active: each == section,
                })
                .collect(),
        })
        .collect()
}

fn embed_types() -> Vec<Offered> {
    vec![
        Offered {
            value: "BUTTONS",
            label: text("e1_tickets_interaction_buttons"),
            title: text("e1_tickets_interaction_buttons_desc"),
        },
        Offered {
            value: "DROPDOWN",
            label: text("e1_tickets_interaction_dropdown"),
            title: text("e1_tickets_interaction_dropdown_desc"),
        },
    ]
}
