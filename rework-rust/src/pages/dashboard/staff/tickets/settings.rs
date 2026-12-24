//! The settings of the tickets: one section at a time, beside the list of them,
//! under what a member still lacks to open one. The route puts back the usual
//! value of each field it isn't sent: the form sends them all.
use runique::prelude::serde_json::{Map, Value, json};
use runique::prelude::*;

use super::{PATH, Rights};
use crate::common::crypto::{hex, random_bytes};
use crate::guild::staff_server;
use crate::guild::tickets;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    emojis::Emojis,
    form_choices::{self, Choice},
    member_visit::Visit,
    page_links::link_to,
    translated_texts::{text, text_with},
};
use crate::settings::SETTINGS;

#[derive(Default, Deserialize)]
pub struct Asked {
    section: Option<String>,
}

/// A section: `(id, icon, label)`.
type Section = (&'static str, &'static str, &'static str);

/// The sections, by space: `(id, label, sections)`.
const SPACES: [(&str, &str, &[Section]); 3] = [
    (
        "operation",
        "tkc2_space_functioning",
        &[
            ("channels", "users", "e1_tickets_sec_channels_title"),
            ("gatekeeping", "shield", "e1_tickets_sec_gatekeeping_title"),
            ("quotas", "sliders-horizontal", "tq_title"),
            ("sla", "clock", "th_sla_section_title"),
            ("inactivity", "bell", "e1_tickets_sec_inactivity_title"),
        ],
    ),
    (
        "messages",
        "tkc2_space_messages",
        &[
            ("embed", "message-square", "e1_tickets_sec_embed_title"),
            ("welcome", "sparkles", "e1_tickets_sec_welcome_title"),
            ("recording", "info", "tn_section_title"),
            ("satisfaction", "star", "e1_tickets_sec_satisfaction_title"),
        ],
    ),
    (
        "beyond",
        "tkc2_space_beyond",
        &[
            ("archive", "archive", "e1_tickets_cfg_archive_title"),
            ("external", "link", "tkc2_external_title"),
        ],
    ),
];
const TYPES: &str = "types";

/// Texts of the fields, empty when nothing was saved.
const TEXTS: [&str; 28] = [
    "ticketCategoryId",
    "ticketLogChannelId",
    "ticketStaffRoleId",
    "ticketChannelId",
    "ticketEmbedTitle",
    "ticketEmbedDesc",
    "ticketEmbedButtonText",
    "ticketDmRelayChannelId",
    "ticketInactivityMessage",
    "ticketStaffReminderChannelId",
    "ticketSatisfactionCommentQuestion",
    "ticketSatisfactionLogChannelId",
    "ticketApprovalChannelId",
    "ticketArchiveCategoryId",
    "ticketRecordingNoticeText",
    "ticketWebSlug",
    "ticketInboundEmailAddress",
    "ticketInboundEmailSecret",
    "ticketEmbedThumbnail",
    "ticketEmbedImage",
    "ticketEmbedFooter",
    "ticketEmbedAuthorName",
    "ticketEmbedAuthorIcon",
    "ticketWelcomeTitle",
    "ticketWelcomeDesc",
    "ticketWelcomeThumbnail",
    "ticketWelcomeImage",
    "ticketWelcomeFooter",
];
/// Texts with a value of their own when none was saved.
const NAMED: [(&str, &str); 6] = [
    ("ticketEmbedColor", "#5865F2"),
    ("ticketWelcomeColor", "#5865F2"),
    ("ticketMode", "CHANNEL"),
    ("ticketOverclaimPermission", "ANY"),
    ("ticketStaffReminderTarget", "TICKET"),
    ("ticketQuotaStaffLoadMode", "OFF"),
];
/// Switches, and whether they are on when nothing was saved.
const SWITCHES: [(&str, bool); 19] = [
    ("ticketAllowOverclaim", true),
    ("ticketAutoClaimOnReply", false),
    ("ticketInactivityEnabled", false),
    ("ticketStaffReminderEnabled", false),
    ("ticketSatisfactionCommentEnabled", true),
    ("ticketSatisfactionLogAnonymous", false),
    ("ticketLockUntilClaim", false),
    ("ticketApprovalEnabled", false),
    ("ticketArchiveKeepOpenerView", false),
    ("ticketHistoryPanelEnabled", true),
    ("ticketSelfReopenEnabled", true),
    ("ticketSelfDeleteEnabled", false),
    ("ticketQuotaOpenEnabled", false),
    ("ticketQuotaCooldownEnabled", false),
    ("ticketQuotaPeriodEnabled", false),
    ("ticketQuotaReopenEnabled", false),
    ("ticketRecordingNoticeEnabled", true),
    ("ticketWebFormEnabled", false),
    ("ticketInboundEmailEnabled", false),
];
/// Numbers, and theirs when none was saved; `None`: left empty.
const NUMBERS: [(&str, Option<i64>); 12] = [
    ("ticketInactivityHours", Some(24)),
    ("ticketStaffReminderMinutes", Some(60)),
    ("ticketSatisfactionCommentTimeout", Some(120)),
    ("ticketQuotaOpenMax", Some(1)),
    ("ticketQuotaCooldownMinutes", Some(30)),
    ("ticketQuotaPeriodMax", Some(5)),
    ("ticketQuotaPeriodHours", Some(24)),
    ("ticketQuotaStaffLoadMax", Some(5)),
    ("ticketQuotaReopenMax", Some(3)),
    ("ticketRecordingNoticeSeconds", Some(10)),
    ("ticketSlaFirstResponseMinutes", None),
    ("ticketSlaResolutionHours", None),
];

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

#[derive(Serialize)]
struct Offered {
    value: &'static str,
    label: String,
    title: String,
}

fn options(pairs: &[(&'static str, &str)]) -> Vec<Offered> {
    pairs
        .iter()
        .map(|&(value, label)| Offered {
            value,
            label: text(label),
            title: String::new(),
        })
        .collect()
}

#[derive(Serialize)]
struct Space {
    key: &'static str,
    label: String,
    items: Vec<NavItem>,
    is_current: bool,
}

#[derive(Serialize)]
struct NavItem {
    id: &'static str,
    icon: &'static str,
    label: String,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct StaffServer {
    name: String,
    categories: Vec<Choice>,
}

/// A line of the profiles the staff answers under.
#[derive(Serialize)]
pub struct Profile {
    /// Its number among the lines of the form.
    at: usize,
    id: String,
    name: String,
    avatar_url: String,
}

/// A kind of ticket, its own button of the panel.
#[derive(Serialize)]
pub struct Kind {
    /// Its number among the lines of the form.
    at: usize,
    /// Just asked for: its window opens.
    is_new: bool,
    values: Map<String, Value>,
    picks: HashMap<&'static str, Vec<Choice>>,
    missing: Vec<&'static str>,
    questions: Vec<Question>,
}

#[derive(Serialize)]
pub struct Question {
    /// Its number among those of its kind.
    at: usize,
    id: String,
    label: String,
    placeholder: String,
    style: String,
    required: bool,
    choices: String,
}

/// `/staff-server/channels`.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StaffAnswer {
    staff_guild_id: Option<String>,
    staff_guild_name: Option<String>,
    #[serde(default)]
    categories: Vec<Choice>,
}

/// `None` when the bot doesn't answer.
pub async fn load(visit: &Visit, rights: &Rights, asked: Asked) -> Option<Settings> {
    let (config, staff, places, roles) = tokio::join!(
        read_answer::<Map<String, Value>>(tickets::settings::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<StaffAnswer>(staff_server::channels::read(
            visit.engine(),
            visit.member.clone()
        )),
        form_choices::places(visit),
        form_choices::roles(visit),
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
    let section = asked
        .section
        .as_deref()
        .and_then(|asked| {
            SPACES
                .iter()
                .flat_map(|(_, _, items)| items.iter().map(|(id, ..)| *id))
                .chain([TYPES])
                .find(|id| *id == asked)
        })
        .unwrap_or("channels");
    let mut values = Map::new();
    for name in TEXTS {
        values.insert(name.into(), Value::from(string(&config, name)));
    }
    for (name, usual) in NAMED {
        let saved = string(&config, name);
        values.insert(
            name.into(),
            Value::from(if saved.is_empty() {
                usual.to_string()
            } else {
                saved
            }),
        );
    }
    let embed_type = if string(&config, "ticketEmbedType") == "DROPDOWN" {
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
        let saved = string(&config, name);
        if is_gone(&saved, list) {
            missing.push(name);
        }
        picks.insert(name, picked(&[saved], list));
    }
    for name in [
        "ticketStaffRoleIds",
        "ticketSupervisorRoleIds",
        "ticketPingRoleIds",
        "ticketQuotaStaffLoadBypassRoleIds",
    ] {
        let ids = strings(&config, name);
        picks.insert(name, picked(&ids, lists.roles));
        values.insert(name.into(), Value::from(ids));
    }
    let staff_server = staff.staff_guild_id.map(|staff_id| StaffServer {
        name: staff.staff_guild_name.unwrap_or(staff_id),
        categories: staff.categories,
    });
    let staff_categories = staff_server
        .as_ref()
        .map(|server| server.categories.as_slice());
    let kinds = kinds_of(&config, &lists, staff_categories);
    let profiles = config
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
        .collect();
    let slug = string(&config, "ticketWebSlug");
    let origin = &SETTINGS.dashboard_origin;
    let support = if slug.is_empty() { id } else { slug.as_str() };
    let spaces = SPACES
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
        .collect();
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
        overclaim: options(&[
            ("ANY", "e1_tickets_overclaim_any"),
            ("SUPERIOR_OR_EQUAL", "e1_tickets_overclaim_superior"),
        ]),
        reminder_targets: options(&[
            ("TICKET", "e1_tickets_staff_reminder_target_ticket"),
            ("DASHBOARD", "e1_tickets_staff_reminder_target_dashboard"),
            ("CHANNEL", "e1_tickets_staff_reminder_target_channel"),
        ]),
        load_modes: options(&[
            ("OFF", "tq_load_off"),
            ("WARN", "tq_load_warn"),
            ("BLOCK", "tq_load_block"),
        ]),
        embed_types: vec![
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
        ],
        button_styles: options(&[
            ("PRIMARY", "e1_tickets_style_primary"),
            ("SECONDARY", "e1_tickets_style_secondary"),
            ("SUCCESS", "e1_tickets_style_success"),
            ("DANGER", "e1_tickets_style_danger"),
        ]),
        modes: options(&[
            ("", "e1_tickets_mode_default"),
            ("CHANNEL", "e1_tickets_mode_channel_opt"),
            ("DM", "e1_tickets_mode_dm_opt"),
            ("THREAD", "e1_tickets_mode_thread_opt"),
        ]),
        answer_styles: options(&[
            ("SHORT", "e1_tickets_answer_short"),
            ("PARAGRAPH", "e1_tickets_answer_paragraph"),
            ("SELECT", "e1_tickets_answer_select"),
            ("RADIO", "e1_tickets_answer_radio"),
            ("FILE", "e1_tickets_answer_file"),
        ]),
        kind_tabs: options(&[
            ("general", "tkc2_type_tab_general"),
            ("access", "tkc2_type_tab_access"),
            ("message", "tkc2_type_tab_message"),
            ("form", "tkc2_type_tab_form"),
            ("rules", "tkc2_type_tab_rules"),
        ]),
    })
}

/// The lists of the server, `None` when Discord didn't answer.
struct Lists<'a> {
    channels: Option<&'a [Choice]>,
    categories: Option<&'a [Choice]>,
    roles: Option<&'a [Choice]>,
}

fn string(object: &Map<String, Value>, name: &str) -> String {
    object
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn strings(object: &Map<String, Value>, name: &str) -> Vec<String> {
    object
        .get(name)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

/// The ids picked, named as the server names them; one it no longer has keeps
/// its id, so that saving doesn't drop it.
fn picked(ids: &[String], list: Option<&[Choice]>) -> Vec<Choice> {
    ids.iter()
        .filter(|id| !id.is_empty())
        .map(|id| Choice {
            id: id.clone(),
            name: list
                .and_then(|list| list.iter().find(|choice| choice.id == *id))
                .map_or_else(|| id.clone(), |choice| choice.name.clone()),
        })
        .collect()
}

/// Saved, but the server no longer has it: the module wouldn't work.
fn is_gone(id: &str, list: Option<&[Choice]>) -> bool {
    list.is_some_and(|list| {
        !id.is_empty() && !list.is_empty() && !list.iter().any(|choice| choice.id == id)
    })
}

/// As the bot keeps them; without any, one made of the former settings.
fn kinds_of(
    config: &Map<String, Value>,
    lists: &Lists,
    staff_categories: Option<&[Choice]>,
) -> Vec<Kind> {
    let saved: Vec<&Map<String, Value>> = config
        .get("ticketTypes")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_object)
        .collect();
    if saved.is_empty() {
        let mut former = Map::new();
        for (from, to) in [
            ("ticketTypeId", "id"),
            ("ticketEmbedButtonText", "label"),
            ("ticketEmbedDesc", "description"),
            ("ticketCategoryId", "categoryId"),
        ] {
            former.insert(to.into(), Value::from(string(config, from)));
        }
        return vec![Kind::of(0, &former, lists, staff_categories)];
    }
    saved
        .into_iter()
        .enumerate()
        .map(|(at, kind)| Kind::of(at, kind, lists, staff_categories))
        .collect()
}

fn cut(text: &str, longest: usize) -> String {
    text.chars().take(longest).collect()
}

/// What a kind or a profile is known by, for one that has none yet.
fn new_id<const N: usize>() -> String {
    random_bytes::<N>().map_or_else(String::new, |bytes| hex(&bytes))
}

impl Settings {
    /// The line `at` of the kinds, as `saved` in it.
    pub fn kind_at(&self, at: usize, saved: &Map<String, Value>) -> Kind {
        let lists = Lists {
            channels: Some(&self.channels),
            categories: Some(&self.categories),
            roles: Some(&self.roles),
        };
        let staff = self.staff_server.as_ref();
        let staff_categories = staff.map(|server| server.categories.as_slice());
        Kind::of(at, saved, &lists, staff_categories)
    }

    /// One more, the `place`th, in the category `category_id` of the settings.
    pub fn new_kind(&self, at: usize, place: usize, category_id: &str) -> Kind {
        let label = text_with(
            "e1_tickets_default_ticket_label",
            &[("index", &place.to_string())],
        );
        let mut saved = Map::new();
        saved.insert("label".into(), Value::from(label));
        saved.insert("categoryId".into(), Value::from(category_id));
        Kind {
            is_new: true,
            ..self.kind_at(at, &saved)
        }
    }

    /// The same kind as `sent`, under a name that says so.
    pub fn copy_of(&self, at: usize, mut sent: Map<String, Value>) -> Kind {
        let suffix = text("tkc2_type_copy_suffix");
        let label = format!("{} {suffix}", string(&sent, "label"));
        sent.insert("label".into(), Value::from(cut(label.trim(), 80)));
        sent.remove("id");
        self.kind_at(at, &sent)
    }
}

impl Profile {
    pub fn new(at: usize) -> Self {
        Self {
            at,
            id: new_id::<6>(),
            name: String::new(),
            avatar_url: String::new(),
        }
    }
}

impl Question {
    /// One more, the `place`th of its kind.
    pub fn new(at: usize, place: usize) -> Self {
        Self {
            at,
            id: format!("field_{}", new_id::<4>()),
            label: text_with(
                "e1_tickets_default_question_label",
                &[("index", &place.to_string())],
            ),
            placeholder: String::new(),
            style: "SHORT".to_string(),
            required: true,
            choices: String::new(),
        }
    }
}

impl Kind {
    fn of(
        at: usize,
        saved: &Map<String, Value>,
        lists: &Lists,
        staff_categories: Option<&[Choice]>,
    ) -> Self {
        let own = |name: &str| string(saved, name);
        let trimmed = |name: &str| own(name).trim().to_string();
        let mut values = Map::new();
        let mut put = |name: &str, value: Value| {
            values.insert(name.into(), value);
        };
        let id = trimmed("id");
        put(
            "id",
            Value::from(if id.is_empty() { new_id::<16>() } else { id }),
        );
        let label = trimmed("label");
        put(
            "label",
            Value::from(if label.is_empty() {
                text_with(
                    "e1_tickets_default_ticket_label",
                    &[("index", &(at + 1).to_string())],
                )
            } else {
                cut(&label, 80)
            }),
        );
        put(
            "description",
            Value::from(cut(&trimmed("description"), 200)),
        );
        let emoji = trimmed("emoji");
        put(
            "emoji",
            Value::from(if emoji.is_empty() {
                "📩".to_string()
            } else {
                cut(&emoji, 64)
            }),
        );
        for name in [
            "welcomeTitle",
            "welcomeDesc",
            "embedColor",
            "embedThumbnail",
            "embedImage",
            "embedFooter",
            "panelTitle",
            "panelDesc",
        ] {
            put(name, Value::from(own(name)));
        }
        let style = own("buttonStyle");
        put(
            "buttonStyle",
            Value::from(
                if ["SECONDARY", "SUCCESS", "DANGER"].contains(&style.as_str()) {
                    style
                } else {
                    "PRIMARY".to_string()
                },
            ),
        );
        let mode = own("mode");
        put(
            "mode",
            Value::from(if ["CHANNEL", "DM", "THREAD"].contains(&mode.as_str()) {
                mode
            } else {
                String::new()
            }),
        );
        for name in ["anonymous", "staffServerRelay", "staffServerChannel"] {
            put(
                name,
                Value::from(saved.get(name) == Some(&Value::Bool(true))),
            );
        }
        put(
            "formEnabled",
            Value::from(
                saved
                    .get("formEnabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(true),
            ),
        );
        // Sent as JSON: `null` follows the server.
        for name in ["lockUntilClaim", "requireApproval"] {
            let shown = match saved.get(name) {
                Some(Value::Bool(true)) => "true",
                Some(Value::Bool(false)) => "false",
                _ => "null",
            };
            put(name, Value::from(shown));
        }
        for name in [
            "quotaOpenMax",
            "quotaCooldownMinutes",
            "quotaPeriodMax",
            "quotaReopenMax",
        ] {
            let shown = saved
                .get(name)
                .and_then(Value::as_f64)
                .map(|number| number.to_string())
                .unwrap_or_default();
            put(name, Value::from(shown));
        }
        let mut picks = HashMap::new();
        let mut missing = Vec::new();
        for (name, list) in [
            ("categoryId", lists.categories),
            ("panelChannelId", lists.channels),
            ("staffServerCategoryId", staff_categories),
        ] {
            let id = own(name);
            if is_gone(&id, list) {
                missing.push(name);
            }
            picks.insert(name, picked(std::slice::from_ref(&id), list));
            values.insert(name.into(), Value::from(id));
        }
        let mut staff = strings(saved, "staffRoleIds");
        if staff.is_empty() && !own("staffRoleId").is_empty() {
            staff.push(own("staffRoleId"));
        }
        picks.insert("staffRoleIds", picked(&staff, lists.roles));
        values.insert("staffRoleIds".into(), Value::from(staff));
        for name in ["supervisorRoleIds", "pingRoleIds", "openerRoleIds"] {
            let ids = strings(saved, name);
            picks.insert(name, picked(&ids, lists.roles));
            values.insert(name.into(), Value::from(ids));
        }
        let questions = saved
            .get("formCustomFields")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_object)
            .enumerate()
            .map(|(number, field)| {
                let id = string(field, "id").trim().to_string();
                let style = string(field, "style");
                Question {
                    at: number,
                    // An empty one would be twice in the form of Discord, which
                    // then refuses it whole.
                    id: if id.is_empty() {
                        format!("field_{}_{}", at + 1, number + 1)
                    } else {
                        id
                    },
                    label: string(field, "label"),
                    placeholder: string(field, "placeholder"),
                    style: if style.is_empty() {
                        "SHORT".to_string()
                    } else {
                        style
                    },
                    required: field.get("required") != Some(&Value::Bool(false)),
                    choices: strings(field, "choices").join(", "),
                }
            })
            .collect();
        Self {
            at,
            is_new: false,
            values,
            picks,
            missing,
            questions,
        }
    }
}

/// What the script writes in the page, its `{…}` left for it to fill.
fn script_texts() -> String {
    let left = |name: &str, keys: &[&str]| {
        let values: Vec<(&str, String)> = keys
            .iter()
            .map(|key| (*key, format!("{{{key}}}")))
            .collect();
        let values: Vec<(&str, &str)> = values
            .iter()
            .map(|(key, value)| (*key, value.as_str()))
            .collect();
        text_with(name, &values)
    };
    json!({
        "active": text("e1_tickets_active_badge"),
        "activeOne": text("tq_active_one"),
        "activeMany": left("tq_active_many", &["count"]),
        "ready": text("tq_ready"),
        "notReady": text("tq_not_ready_title"),
        "progress": left("tkc2_progress", &["done", "total"]),
        "typesDesc": left("e1_tickets_sec_types_desc", &["count"]),
        "channel": text("e1_tickets_badge_channel"),
        "dm": text("e1_tickets_badge_dm"),
        "thread": text("e1_tickets_badge_thread"),
        "globalMode": text("e1_tickets_badge_global_mode"),
        "staffCount": left("tkc2_type_staff_count", &["count"]),
        "inheritedStaff": text("e1_tickets_badge_inherited_staff"),
        "formOne": left("e1_tickets_badge_form_with_questions_one", &["count"]),
        "formMany": left("e1_tickets_badge_form_with_questions_other", &["count"]),
        "direct": text("e1_tickets_badge_direct_creation"),
        "modalTitle": text("tkc2_type_modal_title"),
        "emptyQuestion": left("e1_tickets_err_empty_question", &["index", "type"]),
        "inherit": left("e1_tickets_type_inherit", &["value"]),
        "enabled": text("e1_tickets_type_enabled"),
        "disabled": text("e1_tickets_type_disabled"),
        "embedTitle": text("e1_tickets_default_embed_title"),
        "embedDesc": text("e1_tickets_default_embed_desc"),
        "welcomeTitle": left("e1_tickets_default_welcome_title", &["type_label"]),
        "welcomeDesc": left(
            "e1_tickets_default_welcome_desc",
            &["user", "staff_mention", "description"]
        ),
        "welcomeFooter": left("e1_tickets_default_welcome_footer", &["ticket_id"]),
        "reason": text("tk_preview_reason"),
        "member": text("tkc2_preview_member"),
        "noticeText": text("tn_default_text"),
        "noticeTitle": text("tn_preview_title"),
        "noticeCountdown": left("tn_preview_countdown", &["seconds"]),
    })
    .to_string()
}
