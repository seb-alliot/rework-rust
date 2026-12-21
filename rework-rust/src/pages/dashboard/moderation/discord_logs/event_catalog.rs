//! The events the bot writes in a channel, by category, as
//! `packages/shared/src/logEvents/index.ts` lists them: the bot refuses the others.

pub struct Category {
    pub label: &'static str,
    pub icon: &'static str,
    pub events: &'static [Event],
}

pub struct Event {
    pub kind: &'static str,
    /// The name of its label; that of its description ends with `_d`.
    pub label: &'static str,
    pub nature: Nature,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Nature {
    Plain,
    /// Its message has buttons for the staff: turned off, their requests wait
    /// unseen.
    Interactive,
    /// Written by Discord itself.
    Native,
}

const fn plain(kind: &'static str, label: &'static str) -> Event {
    Event {
        kind,
        label,
        nature: Nature::Plain,
    }
}

const fn interactive(kind: &'static str, label: &'static str) -> Event {
    Event {
        kind,
        label,
        nature: Nature::Interactive,
    }
}

const fn native(kind: &'static str, label: &'static str) -> Event {
    Event {
        kind,
        label,
        nature: Nature::Native,
    }
}

pub const CATEGORIES: [Category; 8] = [
    Category {
        label: "lg_cat_messages",
        icon: "message-circle",
        events: &[
            plain("message_delete", "lg_ev_message_delete"),
            plain("message_edit", "lg_ev_message_edit"),
            plain("message_bulk_delete", "lg_ev_bulk_delete"),
        ],
    },
    Category {
        label: "lg_cat_members",
        icon: "users",
        events: &[
            plain("member_join", "lg_ev_member_join"),
            plain("member_leave", "lg_ev_member_leave"),
            plain("member_roles_update", "lg_ev_roles_update"),
            plain("member_tag_update", "lg_ev_tag_update"),
            plain("member_timeout", "lg_ev_member_timeout"),
        ],
    },
    Category {
        label: "lg_cat_moderation",
        icon: "shield",
        events: &[
            plain("moderation_kick", "lg_ev_kick"),
            plain("moderation_ban", "lg_ev_ban"),
            plain("moderation_unban", "lg_ev_unban"),
            plain("moderation_timeout", "lg_ev_timeout_audit"),
        ],
    },
    Category {
        label: "lg_cat_voice",
        icon: "mic",
        events: &[
            plain("voice_join", "lg_ev_voice_join"),
            plain("voice_leave", "lg_ev_voice_leave"),
            plain("voice_move", "lg_ev_voice_move"),
            plain("voice_moderation", "lg_ev_voice_moderation"),
            plain("voice_panel", "lg_ev_voice_panel"),
        ],
    },
    Category {
        label: "lg_cat_lifecycle",
        icon: "folder",
        events: &[
            plain("channel_lifecycle", "lg_ev_channel_lifecycle"),
            plain("role_lifecycle", "lg_ev_role_lifecycle"),
        ],
    },
    Category {
        label: "lg_cat_automod",
        icon: "filter",
        events: &[
            plain("automod_sanction", "lg_ev_automod_sanction"),
            native("automod_native_alert", "lg_ev_automod_native_alert"),
            plain("automod_ghost_ping", "lg_ev_automod_ghost_ping"),
            plain("automod_spam", "lg_ev_automod_spam"),
            plain("automod_slowmode", "lg_ev_automod_slowmode"),
            plain("automod_files", "lg_ev_automod_files"),
            plain("automod_other_servers", "lg_ev_automod_other_servers"),
            plain("automod_emoji", "lg_ev_automod_emoji"),
            plain("automod_nickname", "lg_ev_automod_nickname"),
            plain("automod_tag", "lg_ev_automod_tag"),
            plain("automod_clans", "lg_ev_automod_clans"),
            plain("vision_blocked", "lg_ev_vision_blocked"),
            interactive("aegis_alert", "lg_ev_aegis_alert"),
        ],
    },
    Category {
        label: "lg_cat_security",
        icon: "shield-alert",
        events: &[
            plain("security_honeypot", "lg_ev_security_honeypot"),
            plain("security_anti_bot", "lg_ev_security_anti_bot"),
            plain("security_shield", "lg_ev_security_shield"),
            interactive("security_admin_lock", "lg_ev_security_admin_lock"),
            plain("security_captcha", "lg_ev_security_captcha"),
            interactive("security_ban_hygiene", "lg_ev_security_ban_hygiene"),
        ],
    },
    Category {
        label: "lg_cat_accounts",
        icon: "user-check",
        events: &[
            plain("alt_detection", "lg_ev_alt_detection"),
            interactive("alt_validation", "lg_ev_alt_validation"),
            interactive(
                "verification_warn_threshold",
                "lg_ev_verification_warn_threshold",
            ),
        ],
    },
];
