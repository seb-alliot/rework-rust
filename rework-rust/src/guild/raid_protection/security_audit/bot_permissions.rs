//! Whether the bot is allowed to do what the server asks of it.
use runique::translation::Lang;

use super::{
    reading::Read,
    report::{Category, Report, Severity},
};
use base::discord::rights::permissions::{
    BAN_MEMBERS, KICK_MEMBERS, MANAGE_GUILD, MANAGE_MESSAGES, MANAGE_NICKNAMES, MANAGE_ROLES,
    MANAGE_WEBHOOKS, MODERATE_MEMBERS, VIEW_AUDIT_LOG,
};

struct Need {
    permission: u128,
    /// The text that names it.
    name: &'static str,
    is_needed: bool,
    /// The text that says what for.
    why: &'static str,
    weight: i64,
}

pub fn check(read: &Read, report: &mut Report) {
    let Some(bot) = read.bot() else {
        report.skip("skip_bot_perms");
        return;
    };
    let missing: Vec<Need> = needs(read)
        .into_iter()
        .filter(|need| need.is_needed && !read.server.grants(bot, need.permission))
        .collect();
    if missing.is_empty() {
        let detail = report.say("bot_perms_ok");
        let title = report.say("perm_bot");
        report.approve(Category::BotPerms, "bot_perms.all", title, detail);
        return;
    }
    for need in missing {
        let permission = report.say(need.name);
        let reason = report.say(need.why);
        let severity = if need.weight >= 6 {
            Severity::Critical
        } else {
            Severity::Warning
        };
        report.flag(
            (Category::BotPerms, &identifier(need.name)),
            severity,
            need.weight,
            "missing_perm",
            &[("permission", &permission), ("reason", &reason)],
        );
    }
}

/// `bot_perms.g_rer_le_serveur`: made from the French name whatever the
/// language, anything but a plain letter becoming `_`.
fn identifier(name: &str) -> String {
    let french = Lang::from("fr").get(&format!("bot.y1_audit_{name}"));
    let mut id = String::from("bot_perms.");
    let mut is_apart = false;
    for letter in french.to_lowercase().chars() {
        if letter.is_ascii_lowercase() {
            id.push(letter);
        } else if !is_apart {
            id.push('_');
        }
        is_apart = !letter.is_ascii_lowercase();
    }
    id
}

fn needs(read: &Read) -> [Need; 9] {
    let (raid, auto_mod) = (read.protection.as_ref(), read.auto_mod.as_ref());
    let settings = read.settings.as_ref();
    let has_honeypot = settings.is_some_and(|on| on.honeypot_enabled);
    [
        Need {
            permission: MANAGE_GUILD,
            name: "perm_manage_guild",
            is_needed: auto_mod.is_some_and(|on| on.discord_auto_mod_enabled),
            why: "why_automod",
            weight: 8,
        },
        Need {
            permission: MODERATE_MEMBERS,
            name: "perm_moderate_members",
            is_needed: has_honeypot
                || auto_mod.is_some_and(|on| on.spam_action == "TIMEOUT")
                || raid.is_some_and(|on| on.scam_filter_action == "DELETE_AND_TIMEOUT"),
            why: "why_timeout",
            weight: 7,
        },
        Need {
            permission: MANAGE_MESSAGES,
            name: "perm_manage_messages",
            is_needed: has_honeypot
                || auto_mod.is_some_and(|on| on.spam_enabled)
                || raid.is_some_and(|on| on.scam_filter_enabled),
            why: "why_messages",
            weight: 7,
        },
        Need {
            permission: MANAGE_ROLES,
            name: "perm_manage_roles",
            is_needed: raid.is_some_and(|on| on.captcha_enabled || on.tag_role_enabled),
            why: "why_roles",
            weight: 6,
        },
        Need {
            permission: KICK_MEMBERS,
            name: "perm_kick_members",
            is_needed: raid.is_some_and(|on| {
                on.captcha_enabled || on.join_lock_kick || on.anti_raid_action == "KICK"
            }),
            why: "why_kick",
            weight: 6,
        },
        Need {
            permission: BAN_MEMBERS,
            name: "perm_ban_members",
            is_needed: true,
            why: "why_ban",
            weight: 5,
        },
        Need {
            permission: MANAGE_NICKNAMES,
            name: "perm_manage_nicknames",
            is_needed: settings.is_some_and(|on| on.auto_nickname_moderation_enabled),
            why: "why_nicknames",
            weight: 4,
        },
        Need {
            permission: VIEW_AUDIT_LOG,
            name: "perm_view_audit_log",
            is_needed: true,
            why: "why_audit_log",
            weight: 5,
        },
        Need {
            permission: MANAGE_WEBHOOKS,
            name: "perm_manage_webhooks",
            is_needed: raid.is_some_and(|on| on.invite_guard_enabled),
            why: "why_webhooks",
            weight: 3,
        },
    ]
}
