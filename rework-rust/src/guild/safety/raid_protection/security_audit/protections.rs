//! The bot's own protections, whether each is on and what turns it on.
use super::{reading::Read, report::Severity};

/// The settings a fix may turn on, by the table that holds them.
pub const RAID: &str = "enable_raid_module";
pub const AUTO_MOD: &str = "enable_automod_module";
pub const SERVER: &str = "enable_guild_module";

pub struct Module {
    pub id: &'static str,
    pub is_on: bool,
    pub severity: Severity,
    pub weight: i64,
    /// Its texts: `{texts}_title`, `_detail`, `_reco`, and `_ok` when it is on.
    pub texts: &'static str,
    /// What turns it on: the table, the setting, the text of the button.
    pub fix: (&'static str, &'static str, &'static str),
    /// What `_ok` says of its settings.
    pub values: Vec<(&'static str, String)>,
}

fn number(value: Option<i32>) -> String {
    value.map_or_else(|| "?".to_owned(), |value| value.to_string())
}

fn text(value: Option<&String>, usual: &str) -> String {
    value.map_or(usual, String::as_str).to_owned()
}

/// The first of the bot's protections, as the report lists them: against raids and
/// scams. A server that never set them has none, but for the images Kotbo Vision
/// checks by itself.
pub fn at_the_door(read: &Read) -> [Module; 6] {
    let (raid, settings) = (read.protection.as_ref(), read.settings.as_ref());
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
    ]
}

/// The next ones: against the staff gone wrong, and what members write.
pub fn once_inside(read: &Read) -> [Module; 8] {
    let (raid, auto_mod) = (read.protection.as_ref(), read.auto_mod.as_ref());
    let settings = read.settings.as_ref();
    [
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
