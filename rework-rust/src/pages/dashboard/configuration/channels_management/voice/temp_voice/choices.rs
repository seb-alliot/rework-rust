//! What the owner of a channel may do, and how its panel looks.
use runique::prelude::*;

use crate::choice_cards::{Described, cards};
use formulaires::channels_management::{MOST_ALLOWED_ROLES, MOST_USERS};
use pages_core::dashboard::shared::{
    forms::shown_choices::ChoiceCard, writing::translated_texts::text_with,
};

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

pub(super) const VISIBILITIES: [Described; 3] = [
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

pub(super) const CLAIMERS: [Described; 2] = [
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

pub(super) const COMPONENTS: [Described; 2] = [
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

pub(super) const MODES: [Described; 2] = [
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

pub(super) const LAYOUTS: [Described; 4] = [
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

pub(super) const COLORS: [Described; 3] = [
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

pub(super) const MENTIONS: [Described; 3] = [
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

/// What the settings of a new channel offer.
#[derive(Serialize)]
pub(super) struct PolicyChoices {
    most_users: i64,
    chats: Vec<ChoiceCard>,
    powers: Vec<ChoiceCard>,
    most_roles: usize,
    roles_full: String,
}

impl PolicyChoices {
    pub(super) fn new() -> Self {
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
