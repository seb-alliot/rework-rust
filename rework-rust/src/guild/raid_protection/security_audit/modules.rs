//! Which of the bot's own protections are on, and where it tells of them.
use runique::prelude::serde_json::json;

use super::{
    reading::Read,
    report::{Category, Entity, Fix, Report, Severity},
};
use base::discord::rights::permissions::SEND_MESSAGES;

const MODULES: Category = Category::Modules;

/// The settings a fix may turn on, by the table that holds them.
const RAID: &str = "enable_raid_module";
const AUTO_MOD: &str = "enable_automod_module";
const SERVER: &str = "enable_guild_module";

/// Turns on the setting `field`.
pub fn turn_on(report: &Report, action: &'static str, field: &str, label: &str) -> Fix {
    Fix {
        action,
        label: report.say(label),
        payload: Some(json!({ "field": field })),
        risky: None,
    }
}

pub fn guard_invites(report: &Report) -> Fix {
    turn_on(report, RAID, "inviteGuardEnabled", "fix_invite_guard")
}

struct Module {
    id: &'static str,
    is_on: bool,
    severity: Severity,
    weight: i64,
    /// Its texts: `{texts}_title`, `_detail`, `_reco`, and `_ok` when it is on.
    texts: &'static str,
    /// What turns it on: the table, the setting, the text of the button.
    fix: (&'static str, &'static str, &'static str),
    /// What `_ok` says of its settings.
    values: Vec<(&'static str, String)>,
}

pub fn check(read: &Read, report: &mut Report) {
    for module in modules(read) {
        let (action, field, label) = module.fix;
        if module.is_on {
            let title = report.say(&format!("{}_title", module.texts));
            let values: Vec<(&str, &str)> = module
                .values
                .iter()
                .map(|(key, value)| (*key, value.as_str()))
                .collect();
            let detail = report.say_with(&format!("{}_ok", module.texts), &values);
            report.approve(MODULES, module.id, title_when_on(&title), detail);
        } else {
            let fix = turn_on(report, action, field, label);
            report
                .flag(
                    (MODULES, module.id),
                    module.severity,
                    module.weight,
                    module.texts,
                    &[],
                )
                .fix = Some(fix);
        }
    }
    check_logs(read, report);

    let has_silent_alerts = read.protection.as_ref().is_some_and(|protection| {
        protection.anti_raid_enabled && is_blank(&protection.anti_raid_alert_channel_id)
    });
    if has_silent_alerts {
        let id = "modules.raid_alert_channel";
        report.flag((MODULES, id), Severity::Warning, 5, "raid_alert", &[]);
    }
}

fn is_blank(id: &Option<String>) -> bool {
    id.as_deref().is_none_or(str::is_empty)
}

/// The titles say what is wrong: « Anti-raid désactivé » becomes « Anti-raid ».
fn title_when_on(title: &str) -> String {
    let title = [" désactivée", " désactivé", " disabled"]
        .into_iter()
        .find_map(|end| title.strip_suffix(end))
        .unwrap_or(title);
    if let Some(rest) = title.strip_prefix("Aucun") {
        format!("Filtre{rest}")
    } else if let Some(rest) = title.strip_prefix("No w") {
        format!("W{rest}")
    } else {
        title.to_owned()
    }
}

/// The bot's protections, as the report lists them. A server that never set
/// them has none, but for the images Kotbo Vision checks by itself.
fn modules(read: &Read) -> [Module; 14] {
    let (raid, auto_mod) = (read.protection.as_ref(), read.auto_mod.as_ref());
    let settings = read.settings.as_ref();
    let number = |value: Option<i32>| value.map_or("?".to_owned(), |value| value.to_string());
    let text = |value: Option<&String>, usual: &str| {
        value.map_or(usual, |value| value.as_str()).to_owned()
    };
    [
        Module {
            id: "modules.antiraid",
            is_on: raid.is_some_and(|on| on.anti_raid_enabled),
            severity: Severity::Critical,
            weight: 10,
            texts: "antiraid",
            fix: (RAID, "antiRaidEnabled", "antiraid_fix"),
            values: vec![
                ("joins", number(raid.map(|on| on.anti_raid_join_threshold))),
                (
                    "seconds",
                    number(raid.map(|on| on.anti_raid_join_window_sec)),
                ),
            ],
        },
        Module {
            id: "modules.captcha",
            is_on: raid.is_some_and(|on| on.captcha_enabled),
            severity: Severity::Warning,
            weight: 6,
            texts: "captcha",
            fix: (RAID, "captchaEnabled", "captcha_fix"),
            values: vec![("mode", text(raid.map(|on| &on.captcha_mode), "IMAGE"))],
        },
        Module {
            id: "modules.scam_filter",
            is_on: raid.is_some_and(|on| on.scam_filter_enabled),
            severity: Severity::Warning,
            weight: 7,
            texts: "scam",
            fix: (RAID, "scamFilterEnabled", "scam_fix"),
            values: vec![("action", text(raid.map(|on| &on.scam_filter_action), "-"))],
        },
        Module {
            id: "modules.scam_images",
            is_on: raid.is_none_or(|on| on.vision_enabled),
            severity: Severity::Warning,
            weight: 5,
            texts: "vision",
            fix: (RAID, "visionEnabled", "vision_fix"),
            values: vec![],
        },
        Module {
            id: "modules.scam_qr",
            is_on: raid.is_some_and(|on| on.scam_qr_filter_enabled),
            severity: Severity::Warning,
            weight: 5,
            texts: "qr",
            fix: (RAID, "scamQrFilterEnabled", "qr_fix"),
            values: vec![],
        },
        Module {
            id: "modules.honeypot",
            is_on: settings.is_some_and(|on| on.honeypot_enabled),
            severity: Severity::Warning,
            weight: 5,
            texts: "honeypot",
            fix: (SERVER, "honeypotEnabled", "honeypot_fix"),
            values: vec![],
        },
        Module {
            id: "modules.admin_lock",
            is_on: auto_mod.is_some_and(|on| on.admin_lock_enabled),
            severity: Severity::Critical,
            weight: 9,
            texts: "admin_lock",
            fix: (AUTO_MOD, "adminLockEnabled", "admin_lock_fix"),
            values: vec![],
        },
        Module {
            id: "modules.burst_suspend",
            is_on: auto_mod.is_some_and(|on| on.burst_suspend_enabled),
            severity: Severity::Warning,
            weight: 7,
            texts: "burst",
            fix: (AUTO_MOD, "burstSuspendEnabled", "burst_fix"),
            values: vec![
                (
                    "actions",
                    number(auto_mod.map(|on| on.burst_suspend_fast_limit)),
                ),
                (
                    "seconds",
                    number(auto_mod.map(|on| on.burst_suspend_fast_window_sec)),
                ),
            ],
        },
        Module {
            id: "modules.automod_spam",
            is_on: auto_mod.is_some_and(|on| on.spam_enabled),
            severity: Severity::Warning,
            weight: 6,
            texts: "spam",
            fix: (AUTO_MOD, "spamEnabled", "spam_fix"),
            values: vec![
                ("limit", number(auto_mod.map(|on| on.spam_limit))),
                (
                    "seconds",
                    number(auto_mod.map(|on| on.spam_interval_seconds)),
                ),
            ],
        },
        Module {
            id: "modules.automod_mentions",
            is_on: auto_mod.is_some_and(|on| on.mentions_enabled),
            severity: Severity::Warning,
            weight: 4,
            texts: "mentions",
            fix: (AUTO_MOD, "mentionsEnabled", "fix_mentions"),
            values: vec![("limit", number(auto_mod.map(|on| on.mentions_limit)))],
        },
        Module {
            id: "modules.automod_invites",
            is_on: auto_mod.is_some_and(|on| on.invite_filter_enabled || on.links_enabled),
            severity: Severity::Info,
            weight: 3,
            texts: "invfilter",
            fix: (AUTO_MOD, "inviteFilterEnabled", "invfilter_fix"),
            values: vec![],
        },
        Module {
            id: "modules.profanity",
            is_on: auto_mod.is_some_and(|on| on.profanity_enabled || on.custom_words_enabled),
            severity: Severity::Info,
            weight: 3,
            texts: "words",
            fix: (AUTO_MOD, "profanityEnabled", "fix_profanity"),
            values: vec![],
        },
        Module {
            id: "modules.nickname",
            is_on: settings.is_some_and(|on| on.auto_nickname_moderation_enabled),
            severity: Severity::Info,
            weight: 2,
            texts: "nick",
            fix: (SERVER, "autoNicknameModerationEnabled", "nick_fix"),
            values: vec![],
        },
        Module {
            id: "modules.reports",
            is_on: raid.is_some_and(|on| on.reports_enabled),
            severity: Severity::Info,
            weight: 3,
            texts: "reports",
            fix: (RAID, "reportsEnabled", "reports_fix"),
            values: vec![],
        },
    ]
}

/// The channel where the bot tells what it does: without it, nobody sees the
/// rest.
fn check_logs(read: &Read, report: &mut Report) {
    let id = "modules.log_channel";
    let settings = read.settings.as_ref();
    let channel_id = settings
        .and_then(|settings| settings.log_channel_id.as_deref())
        .filter(|channel_id| !channel_id.is_empty());
    let Some(channel_id) = channel_id else {
        report.flag((MODULES, id), Severity::Critical, 8, "logs_none", &[]);
        return;
    };
    let values = [("channelId", channel_id)];
    let Some(channel) = read.server.channel(channel_id) else {
        report.flag(
            (MODULES, id),
            Severity::Critical,
            8,
            "logs_missing",
            &values,
        );
        return;
    };
    let is_mute = read
        .bot()
        .is_some_and(|bot| !read.server.allows(channel_id, bot, SEND_MESSAGES));
    if is_mute {
        report
            .flag((MODULES, id), Severity::Critical, 8, "logs_perm", &values)
            .entities = Some(vec![Entity::new("channel", &channel.id, &channel.name)]);
    } else {
        let detail = report.say_with("logs_ok_detail", &[("channel", &channel.name)]);
        report.approve(MODULES, id, report.say("logs_ok_title"), detail);
    }
}
