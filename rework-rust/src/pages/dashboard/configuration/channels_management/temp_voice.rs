//! The voice channels members make by joining one: which ones, what their owner
//! may do, how their panel looks, and those that are open.
use runique::{
    prelude::{
        serde_json::{Value, from_value},
        *,
    },
    translation::current_lang,
};

use super::{
    PATH,
    answer::{self, Answer, Generator, ModPermissions, Policy},
    choice_cards::{Card, Described, cards},
    rows::{RowState, Which, keys},
};
use crate::formulaires::channels_management::{MOST_ALLOWED_ROLES, MOST_USERS};
use crate::pages::dashboard::shared::{
    form_choices::{self, Choice, keeping},
    measures::PageTab,
    member_visit::Visit,
    page_links::link_to,
    translated_texts::{number, text, text_with},
};

/// The limits of the bot (`tempVoiceService.ts`, `packages/shared/src/tempVoice`).
pub const MOST_GENERATORS: usize = 25;
const HANDOVER: (u32, u32) = (10, 300);

const USER: (&str, &str) = ("user", "{user}");

const POWERS: [Described; 5] = [
    ("mute", "cm_tv_power_mute", &["cm_tv_power_mute_hint"]),
    ("deafen", "cm_tv_power_deafen", &["cm_tv_power_deafen_hint"]),
    ("move", "cm_tv_power_move", &["cm_tv_power_move_hint"]),
    (
        "manageChannel",
        "cm_tv_power_manage_channel",
        &["cm_tv_power_manage_channel_hint"],
    ),
    (
        "manageMessages",
        "cm_tv_power_manage_messages",
        &["cm_tv_power_manage_messages_hint"],
    ),
];
const CHATS: [Described; 5] = [
    (
        "inherit",
        "cm_tv_chat_inherit",
        &["cm_tv_chat_inherit_hint"],
    ),
    ("open", "cm_tv_chat_open", &["cm_tv_chat_open_hint"]),
    (
        "inVoice",
        "cm_tv_chat_inVoice",
        &["cm_tv_chat_inVoice_hint"],
    ),
    ("locked", "cm_tv_chat_locked", &["cm_tv_chat_locked_hint"]),
    ("nobody", "cm_tv_chat_nobody", &["cm_tv_chat_nobody_hint"]),
];
const VISIBILITIES: [Described; 3] = [
    (
        "tous",
        "cm_tv_visibilite_tous",
        &["cm_tv_visibilite_tous_hint"],
    ),
    (
        "acces",
        "cm_tv_visibilite_acces",
        &["cm_tv_visibilite_acces_hint"],
    ),
    (
        "prive",
        "cm_tv_visibilite_prive",
        &["cm_tv_visibilite_prive_hint"],
    ),
];
const CLAIMERS: [Described; 2] = [
    (
        "present",
        "cm_tv_own_who_present",
        &["cm_tv_own_who_present_hint"],
    ),
    (
        "moderators",
        "cm_tv_own_who_moderators",
        &["cm_tv_own_who_moderators_hint"],
    ),
];
const COMPONENTS: [Described; 2] = [
    ("V2", "cm_tv_panel_components_v2", &[]),
    (
        "V1",
        "cm_tv_panel_components_v1",
        &[
            "cm_tv_panel_components_v1_limit_channels",
            "cm_tv_panel_components_v1_limit_ephemeral",
        ],
    ),
];
const MODES: [Described; 2] = [
    (
        "CLASSIC",
        "cm_tv_panel_mode_classic",
        &["cm_tv_panel_mode_classic_hint"],
    ),
    (
        "FLAT",
        "cm_tv_panel_mode_flat",
        &["cm_tv_panel_mode_flat_hint"],
    ),
];
const LAYOUTS: [Described; 4] = [
    (
        "GRID3",
        "cm_tv_panel_state_layout_grid3",
        &["cm_tv_panel_state_layout_grid3_hint"],
    ),
    (
        "GRID2",
        "cm_tv_panel_state_layout_grid2",
        &["cm_tv_panel_state_layout_grid2_hint"],
    ),
    (
        "TABLE",
        "cm_tv_panel_state_layout_table",
        &["cm_tv_panel_state_layout_table_hint"],
    ),
    (
        "CARDS",
        "cm_tv_panel_state_layout_cards",
        &["cm_tv_panel_state_layout_cards_hint"],
    ),
];
const COLORS: [Described; 3] = [
    (
        "NEUTRAL",
        "cm_tv_panel_state_colors_neutral",
        &["cm_tv_panel_state_colors_neutral_hint"],
    ),
    (
        "DARK",
        "cm_tv_panel_state_colors_dark",
        &["cm_tv_panel_state_colors_dark_hint"],
    ),
    (
        "LIGHT",
        "cm_tv_panel_state_colors_light",
        &["cm_tv_panel_state_colors_light_hint"],
    ),
];
const MENTIONS: [Described; 3] = [
    (
        "panel",
        "cm_tv_owner_mention_panel",
        &["cm_tv_owner_mention_panel_hint"],
    ),
    (
        "message",
        "cm_tv_owner_mention_message",
        &["cm_tv_owner_mention_message_hint"],
    ),
    (
        "none",
        "cm_tv_owner_mention_none",
        &["cm_tv_owner_mention_none_hint"],
    ),
];
/// For who has no role to reserve a channel with.
pub const FALLBACKS: [Described; 3] = [
    ("ANY_ROLE", "cm_tv_panel_reservation_fallback_any_role", &[]),
    ("MEMBERS", "cm_tv_panel_reservation_fallback_members", &[]),
    (
        "FORBIDDEN",
        "cm_tv_panel_reservation_fallback_forbidden",
        &[],
    ),
];

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Generators,
    Permissions,
    Panel,
    Open,
}

const PARTS: [(Part, &str, &str, &str); 4] = [
    (
        Part::Generators,
        "generators",
        "cm_tv_tab_generators",
        "volume-2",
    ),
    (
        Part::Permissions,
        "permissions",
        "cm_tv_tab_permissions",
        "lock",
    ),
    (Part::Panel, "panel", "cm_tv_tab_panel", "grid"),
    (Part::Open, "active", "cm_tv_tab_active", "user"),
];

#[derive(Serialize)]
pub struct TempVoice {
    is_on: bool,
    parts: Vec<PageTab>,
    /// One of them.
    generators: Option<Generators>,
    permissions: Option<Permissions>,
    panel: Option<Panel>,
    open: Option<OpenChannels>,
}

/// What the settings of a new channel offer.
#[derive(Serialize)]
struct PolicyChoices {
    most_users: i64,
    chats: Vec<Card>,
    powers: Vec<Card>,
    most_roles: usize,
    roles_full: String,
}

impl PolicyChoices {
    fn new() -> Self {
        Self {
            most_users: MOST_USERS,
            chats: cards(&CHATS),
            powers: cards(&POWERS),
            most_roles: MOST_ALLOWED_ROLES,
            roles_full: text_with(
                "cm_tv_auto_allow_full",
                &[("max", &MOST_ALLOWED_ROLES.to_string())],
            ),
        }
    }
}

#[derive(Serialize)]
pub struct Generators {
    channel_id: Option<String>,
    category_id: Option<String>,
    name_template: String,
    required_role_id: Option<String>,
    others: Vec<GeneratorCard>,
    /// Where one more comes from, and where they are changed.
    list: String,
    most: usize,
    name_example: String,
    user_hint: String,
    voices: Vec<Choice>,
    categories: Vec<Choice>,
    roles: Vec<Choice>,
    choices: PolicyChoices,
    /// Whether each generator may have a panel of its own.
    has_own_panels: bool,
    #[serde(skip)]
    server: ModPermissions,
}

/// A generator, in a form of its own.
#[derive(Serialize)]
pub struct GeneratorCard {
    state: RowState,
    title: String,
    settings: Generator,
    panel: Vec<OwnChoice>,
    /// How many of `panel` it has, in words.
    badge: String,
}

/// One setting of the panel of a generator, or the server's.
#[derive(Serialize)]
struct OwnChoice {
    name: &'static str,
    label: String,
    value: String,
    inherits: String,
    options: Vec<Card>,
}

#[derive(Serialize)]
struct Permissions {
    policy: Policy,
    choices: PolicyChoices,
    roles: Vec<Choice>,
    visibilities: Vec<Card>,
    handover: Vec<Switch>,
    sends_message: bool,
    delay: i64,
    shortest_delay: u32,
    longest_delay: u32,
    delay_hint: String,
    claimers: Vec<Card>,
    claimer: String,
}

#[derive(Serialize)]
struct Switch {
    name: &'static str,
    label: String,
    hint: String,
    is_on: bool,
}

#[derive(Serialize)]
struct Panel {
    has_own_panels: bool,
    components: Vec<Card>,
    component: String,
    modes: Vec<Card>,
    mode: String,
    layouts: Vec<Card>,
    layout: String,
    mentions: Vec<Card>,
    mention: String,
    colors: Vec<Card>,
    color: String,
}

#[derive(Serialize)]
struct OpenChannels {
    channels: Vec<OpenChannel>,
    roles: Vec<Choice>,
}

#[derive(Serialize)]
struct OpenChannel {
    id: String,
    name: String,
    creator: String,
    avatar: Option<String>,
    members: String,
    role_id: Option<String>,
}

/// `/channels-management/temp-voice/channels`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TempChannel {
    id: String,
    name: String,
    creator_name: String,
    creator_avatar: Option<String>,
    members_count: i64,
    role_id: Option<String>,
}

pub async fn load(visit: &Visit, here: &str, asked: Option<&str>) -> Option<TempVoice> {
    let (answer, open, places, voices, roles) = tokio::join!(
        answer::ask(visit),
        visit.ask_bot::<Vec<TempChannel>>("/channels-management/temp-voice/channels"),
        form_choices::places(visit),
        form_choices::voice_channels(visit),
        form_choices::roles(visit),
    );
    let answer = answer?;
    let is_on = answer.temp_voice_enabled;
    let part = PARTS
        .iter()
        .find_map(|(part, name, ..)| (is_on && asked == Some(name)).then_some(*part))
        .unwrap_or(Part::Generators);
    let open = open.unwrap_or_default();
    let mut shown = TempVoice {
        is_on,
        parts: parts(here, part, open.len()),
        generators: None,
        permissions: None,
        panel: None,
        open: None,
    };
    let roles = roles.unwrap_or_default();
    match part {
        Part::Generators => {
            shown.generators = Some(generators(
                generators_address(visit),
                answer,
                voices.unwrap_or_default(),
                places.unwrap_or_default().categories,
                roles,
            ));
        }
        Part::Permissions => shown.permissions = Some(permissions(answer, roles)),
        Part::Panel => shown.panel = Some(panel(answer.temp_voice_mod_permissions)),
        Part::Open => shown.open = Some(open_channels(open, roles)),
    }
    Some(shown)
}

fn parts(here: &str, shown: Part, open: usize) -> Vec<PageTab> {
    PARTS
        .into_iter()
        .map(|(part, name, label, icon)| PageTab {
            label: match (part, open) {
                (Part::Open, 1..) => format!("{} ({open})", text(label)),
                _ => text(label),
            },
            icon,
            href: if part == Part::Generators {
                here.to_string()
            } else {
                format!("{here}?sub={name}")
            },
            active: part == shown,
        })
        .collect()
}

/// Where the generators besides the main one are changed.
pub fn generators_address(visit: &Visit) -> String {
    link_to(visit.guild_id(), &format!("{PATH}/temp-voice/generators"))
}

/// A generator, and what it is drawn with.
pub async fn one_generator(visit: &Visit, which: Which) -> Option<(GeneratorCard, Generators)> {
    let (answer, places, voices, roles) = tokio::join!(
        answer::ask(visit),
        form_choices::places(visit),
        form_choices::voice_channels(visit),
        form_choices::roles(visit),
    );
    let mut all = generators(
        generators_address(visit),
        answer?,
        voices.unwrap_or_default(),
        places.unwrap_or_default().categories,
        roles.unwrap_or_default(),
    );
    // The main one is the first.
    let next = all.others.len() + 2;
    let card = match which {
        Which::New => {
            let usual = Generator {
                name_template: text_with("cm_tv_default_name_template", &[USER]),
                ..Generator::default()
            };
            GeneratorCard::of(RowState::added(&all.list), usual, next, &all.server)
        }
        Which::At(at) if at < all.others.len() => all.others.swap_remove(at),
        Which::At(_) => return None,
        Which::Sent(row, state) => GeneratorCard::of(state, generator_in(row), next, &all.server),
    };
    Some((card, all))
}

fn generator_in(row: Value) -> Generator {
    from_value(row).unwrap_or_default()
}

fn generators(
    list: String,
    answer: Answer,
    voices: Vec<Choice>,
    categories: Vec<Choice>,
    roles: Vec<Choice>,
) -> Generators {
    let server = answer.temp_voice_mod_permissions;
    let usual_name = text_with("cm_tv_default_name_template", &[USER]);
    let row_keys = keys(&answer.temp_voice_generators);
    let others = answer.temp_voice_generators.into_iter().map(generator_in);
    let others: Vec<Generator> = others.collect();
    let saved = |main: &Option<String>, of: fn(&Generator) -> &Option<String>| {
        [main.clone()]
            .into_iter()
            .chain(others.iter().map(|each| of(each).clone()))
            .collect::<Vec<_>>()
    };
    let keep = |choices, saved: Vec<Option<String>>| {
        keeping(choices, &saved.iter().collect::<Vec<_>>(), "")
    };
    let mut roles_saved = saved(&answer.temp_voice_required_role_id, |each| {
        &each.required_role_id
    });
    roles_saved.extend(allowed(others.iter().map(|each| &each.policy)));
    Generators {
        voices: keep(
            voices,
            saved(&answer.temp_voice_channel_id, |each| &each.channel_id),
        ),
        categories: keep(
            categories,
            saved(&answer.temp_voice_category_id, |each| &each.category_id),
        ),
        roles: keep(roles, roles_saved),
        // The main one is the first.
        others: others
            .into_iter()
            .zip(row_keys)
            .enumerate()
            .map(|(index, (each, key))| {
                GeneratorCard::of(RowState::of(&list, &key), each, index + 2, &server)
            })
            .collect(),
        list,
        channel_id: answer.temp_voice_channel_id,
        category_id: answer.temp_voice_category_id,
        name_template: answer
            .temp_voice_name_template
            .filter(|name| !name.is_empty())
            .unwrap_or(usual_name),
        required_role_id: answer.temp_voice_required_role_id,
        most: MOST_GENERATORS,
        name_example: text_with("cm_template_user_placeholder", &[USER]),
        user_hint: text_with("cm_user_placeholder_hint", &[("code", USER.1)]),
        choices: PolicyChoices::new(),
        has_own_panels: server.per_generator_presentation,
        server,
    }
}

fn allowed<'a>(policies: impl Iterator<Item = &'a Policy>) -> impl Iterator<Item = Option<String>> {
    policies.flat_map(|policy| policy.auto_allow_role_ids.iter().cloned().map(Some))
}

impl GeneratorCard {
    fn of(state: RowState, settings: Generator, number: usize, server: &ModPermissions) -> Self {
        let choice = |name, label, own: &Option<String>, servers: &str, options: &[Described]| {
            let options = cards(options);
            let picked = options
                .iter()
                .find(|option| option.value == servers)
                .map_or(servers, |option| &option.label);
            OwnChoice {
                name,
                label: text(label),
                value: own.clone().unwrap_or_default(),
                inherits: text_with("cm_tv_panel_per_gen_inherit", &[("value", picked)]),
                options,
            }
        };
        let panel = vec![
            choice(
                "panelMode",
                "cm_tv_panel_mode_label",
                &settings.panel_mode,
                &server.panel_mode,
                &MODES,
            ),
            choice(
                "panelComponents",
                "cm_tv_panel_components_label",
                &settings.panel_components,
                &server.panel_components,
                &COMPONENTS,
            ),
            choice(
                "stateLayout",
                "cm_tv_panel_state_layout_label",
                &settings.state_layout,
                &server.state_layout,
                &LAYOUTS,
            ),
            choice(
                "stateColors",
                "cm_tv_panel_state_colors_label",
                &settings.state_colors,
                &server.state_colors,
                &COLORS,
            ),
            choice(
                "reservationFallbackMode",
                "cm_tv_panel_reservation_fallback_label",
                &settings.reservation_fallback_mode,
                &server.reservation_fallback_mode,
                &FALLBACKS,
            ),
        ];
        let own = panel.iter().filter(|each| !each.value.is_empty()).count();
        Self {
            title: text_with("cm_generator_n", &[("n", &number.to_string())]),
            badge: match own {
                0 => text("cm_tv_panel_per_gen_badge_inherits"),
                own => text_with(
                    "cm_tv_panel_per_gen_badge_overrides",
                    &[("count", &own.to_string())],
                ),
            },
            state,
            settings,
            panel,
        }
    }
}

fn permissions(answer: Answer, roles: Vec<Choice>) -> Permissions {
    let policy = answer.temp_voice_defaults;
    let server = answer.temp_voice_mod_permissions;
    let switch = |name, label, hint, is_on| Switch {
        name,
        label: text(label),
        hint: text(hint),
        is_on,
    };
    let saved: Vec<_> = allowed([&policy].into_iter()).collect();
    let (shortest, longest) = HANDOVER;
    Permissions {
        roles: keeping(roles, &saved.iter().collect::<Vec<_>>(), ""),
        choices: PolicyChoices::new(),
        visibilities: cards(&VISIBILITIES),
        policy,
        handover: vec![
            switch(
                "handoverDmEnabled",
                "cm_tv_own_dm_label",
                "cm_tv_own_dm_hint",
                server.handover_dm_enabled,
            ),
            switch(
                "claimEmbedEnabled",
                "cm_tv_own_embed_label",
                "cm_tv_own_embed_hint",
                server.claim_embed_enabled,
            ),
            switch(
                "moderatorClaimOverride",
                "cm_tv_own_override_label",
                "cm_tv_own_override_hint",
                server.moderator_claim_override,
            ),
            switch(
                "deleteWhenEmpty",
                "cm_tv_own_delete_label",
                "cm_tv_own_delete_hint",
                server.delete_when_empty,
            ),
        ],
        sends_message: server.handover_dm_enabled,
        delay: server.handover_delay_seconds,
        shortest_delay: shortest,
        longest_delay: longest,
        delay_hint: text_with(
            "cm_tv_own_delay_hint",
            &[
                ("min", &shortest.to_string()),
                ("max", &longest.to_string()),
            ],
        ),
        claimers: cards(&CLAIMERS),
        claimer: server.claim_who,
    }
}

fn panel(server: ModPermissions) -> Panel {
    Panel {
        has_own_panels: server.per_generator_presentation,
        components: cards(&COMPONENTS),
        component: server.panel_components,
        modes: cards(&MODES),
        mode: server.panel_mode,
        layouts: cards(&LAYOUTS),
        layout: server.state_layout,
        mentions: cards(&MENTIONS),
        mention: server.owner_mention_placement,
        colors: cards(&COLORS),
        color: server.state_colors,
    }
}

fn open_channels(open: Vec<TempChannel>, roles: Vec<Choice>) -> OpenChannels {
    let saved: Vec<_> = open.iter().map(|channel| &channel.role_id).collect();
    OpenChannels {
        roles: keeping(roles, &saved, ""),
        channels: open
            .into_iter()
            .map(|channel| OpenChannel {
                id: channel.id,
                name: channel.name,
                creator: channel.creator_name,
                avatar: channel.creator_avatar,
                members: connected(channel.members_count),
                role_id: channel.role_id,
            })
            .collect(),
    }
}

/// French keeps the singular for none.
fn connected(count: i64) -> String {
    let is_one = count == 1 || (count == 0 && current_lang().code() == "fr");
    let name = if is_one {
        "cm_members_connected_one"
    } else {
        "cm_members_connected_other"
    };
    text_with(name, &[("count", &number(count))])
}
