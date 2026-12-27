//! The kinds of logs by family, in the order of `packages/shared/src/logEvents/index.ts`:
//! the bot refuses the others.

/// A family, then its kinds.
pub const FAMILIES: [(&str, &[&str]); 11] = [
    ("channels", &["channel_lifecycle", "webhook_update"]),
    ("roles", &["role_lifecycle", "role_reorder"]),
    (
        "server",
        &[
            "server_update",
            "integration_update",
            "bot_update",
            "automod_rule_update",
            "scheduled_event",
            "scheduled_event_user",
        ],
    ),
    (
        "members",
        &[
            "member_join",
            "member_leave",
            "member_roles_update",
            "member_tag_update",
            "member_timeout",
            "member_nickname",
            "member_avatar",
            "member_boost",
            "member_prune",
        ],
    ),
    (
        "messages",
        &[
            "message_delete",
            "message_edit",
            "message_bulk_delete",
            "message_pin",
        ],
    ),
    (
        "voice",
        &[
            "voice_join",
            "voice_leave",
            "voice_move",
            "voice_moderation",
            "voice_panel",
            "stage_update",
        ],
    ),
    (
        "emojis",
        &[
            "emoji_update",
            "sticker_update",
            "soundboard_update",
            "reaction_update",
        ],
    ),
    (
        "moderation",
        &[
            "moderation_kick",
            "moderation_ban",
            "moderation_unban",
            "moderation_timeout",
        ],
    ),
    (
        "automod",
        &[
            "automod_sanction",
            "automod_native_alert",
            "automod_ghost_ping",
            "automod_spam",
            "automod_slowmode",
            "automod_files",
            "automod_other_servers",
            "automod_emoji",
            "automod_nickname",
            "automod_tag",
            "automod_clans",
            "vision_blocked",
            "aegis_alert",
        ],
    ),
    (
        "security",
        &[
            "security_honeypot",
            "security_anti_bot",
            "security_shield",
            "security_admin_lock",
            "security_captcha",
            "security_ban_hygiene",
        ],
    ),
    (
        "accounts",
        &[
            "alt_detection",
            "alt_validation",
            "alt_sanction",
            "verification_warn_threshold",
        ],
    ),
];

/// The name of the label of `kind`; that of its description ends with `_d`.
pub fn label_of(kind: &str) -> String {
    let name = match kind {
        "message_bulk_delete" => "bulk_delete",
        "member_roles_update" => "roles_update",
        "member_tag_update" => "tag_update",
        "moderation_kick" => "kick",
        "moderation_ban" => "ban",
        "moderation_unban" => "unban",
        "moderation_timeout" => "timeout_audit",
        _ => kind,
    };
    format!("lg_ev_{name}")
}
