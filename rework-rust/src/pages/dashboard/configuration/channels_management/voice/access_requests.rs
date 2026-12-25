//! Who is let in a temporary channel that is locked, and what the staff may do in
//! those of others.
use runique::prelude::*;

use super::temp_voice::FALLBACKS;
use crate::{
    answer::{self, AccessRequest, ModPermissions},
    choice_cards::{Described, cards},
};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use forms_channels_management::{MOST_ROLES, OVERFLOWS, RESPONDERS};
use tools::{
    forms::{
        form_choices::{Choice, SelectOption, with_missing_choices},
        shown_choices::ChoiceCard,
    },
    writing::translated_texts::{text, text_with},
};

const NOTIFIED: [Described; 3] = [
    (
        "VOICE",
        "cm_ar_notify_voice_channel",
        &["cm_ar_notify_voice_channel_hint"],
    ),
    ("DM", "cm_ar_notify_dm", &["cm_ar_notify_dm_hint"]),
    (
        "CHANNEL",
        "cm_ar_notify_dedicated",
        &["cm_ar_notify_dedicated_hint"],
    ),
];

#[derive(Serialize)]
pub struct AccessRequests {
    request: AccessRequest,
    responders: Vec<SelectOption>,
    notified: Vec<ChoiceCard>,
    channels: Vec<Choice>,
    permissions: Vec<Permission>,
    is_compact: bool,
    roles: Vec<Choice>,
    reservable: Vec<String>,
    most_roles: usize,
    roles_full: String,
    overflow: String,
    overflows: Vec<SelectOption>,
    voices: Vec<Choice>,
    fallback_channel: Option<String>,
    fallbacks: Vec<SelectOption>,
}

/// What the staff may do in the channel of someone else.
#[derive(Serialize)]
struct Permission {
    name: &'static str,
    label: String,
    options: [SelectOption; 2],
}

pub async fn load(visit: &Visit) -> Option<AccessRequests> {
    let (answer, channels, voices, roles) = tokio::join!(
        answer::ask(visit),
        server_choices::writable_channels(visit),
        server_choices::voice_channels(visit),
        server_choices::roles(visit),
    );
    let answer = answer?;
    let request = answer.temp_voice_access_request;
    let staff = answer.temp_voice_mod_permissions;
    let picked = |options: &[(&str, &str)], value: &str| {
        options
            .iter()
            .map(|(each, name)| SelectOption::of(each, name, *each == value))
            .collect()
    };
    let reservable: Vec<_> = staff
        .reservable_role_ids
        .iter()
        .cloned()
        .map(Some)
        .collect();
    Some(AccessRequests {
        responders: picked(&RESPONDERS, &request.responders),
        notified: cards(&NOTIFIED),
        channels: with_missing_choices(
            channels.unwrap_or_default(),
            &[&request.notify_channel_id],
            "",
        ),
        permissions: permissions(&staff),
        is_compact: staff.panel_compact_mode,
        roles: with_missing_choices(
            roles.unwrap_or_default(),
            &reservable.iter().collect::<Vec<_>>(),
            "",
        ),
        most_roles: MOST_ROLES,
        roles_full: text_with(
            "cm_ar_reservation_roles_full",
            &[("max", &MOST_ROLES.to_string())],
        ),
        overflows: picked(&OVERFLOWS, &staff.reservation_overflow),
        overflow: staff.reservation_overflow,
        voices: with_missing_choices(
            voices.unwrap_or_default(),
            &[&staff.reservation_fallback_channel_id],
            "",
        ),
        fallback_channel: staff.reservation_fallback_channel_id,
        fallbacks: FALLBACKS
            .iter()
            .map(|(each, name, _)| {
                SelectOption::of(each, name, *each == staff.reservation_fallback_mode)
            })
            .collect(),
        reservable: staff.reservable_role_ids,
        request,
    })
}

fn permissions(staff: &ModPermissions) -> Vec<Permission> {
    [
        ("canRename", "cm_ar_admin_rename", staff.can_rename),
        (
            "canChangeLimit",
            "cm_ar_admin_limit",
            staff.can_change_limit,
        ),
        ("canLock", "cm_ar_admin_lock", staff.can_lock),
        (
            "canChangeWriteMode",
            "cm_ar_admin_text_chat_mode",
            staff.can_change_write_mode,
        ),
        (
            "canKickOrBan",
            "cm_ar_admin_kick_ban",
            staff.can_kick_or_ban,
        ),
        ("canReserve", "cm_ar_admin_reserve", staff.can_reserve),
        ("canTransfer", "cm_ar_admin_transfer", staff.can_transfer),
    ]
    .into_iter()
    .map(|(name, label, may)| Permission {
        name,
        label: text(label),
        options: [
            SelectOption::of("true", "cm_ar_admin_opt_staff", may),
            SelectOption::of("false", "cm_ar_admin_opt_admin_only", !may),
        ],
    })
    .collect()
}
