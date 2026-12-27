//! How Discord's own settings protect the server.
use super::{
    reading::Read,
    report::{Category, Fix, Payload, Report, Severity},
};

const VERIFICATION_LEVELS: [&str; 5] = ["None", "Low", "Medium", "High", "VeryHigh"];
const CONTENT_FILTERS: [&str; 3] = ["Disabled", "MembersWithoutRoles", "AllMembers"];

const LOW: usize = 1;
const MEDIUM: usize = 2;
const ALL_MEMBERS: usize = 2;
const ALL_MESSAGES: u8 = 0;
const ONLY_MENTIONS: u8 = 1;

/// The kind of AutoMod rule that stops too many mentions.
const MENTION_SPAM: u8 = 5;

const DISCORD: Category = Category::Discord;

pub fn check(read: &Read, report: &mut Report) {
    let settings = &read.server.protection;

    let level = VERIFICATION_LEVELS
        .get(settings.verification_level)
        .copied()
        .unwrap_or_default();
    let id = "discord.verification_level";
    if settings.verification_level <= LOW {
        let fix = setting(report, "verif_fix", "verificationLevel", MEDIUM);
        report
            .flag(
                (DISCORD, id),
                Severity::Critical,
                10,
                "verif",
                &[("level", level)],
            )
            .fix = Some(fix);
    } else {
        let detail = report.say_with("verif_ok_detail", &[("level", level)]);
        report.approve(DISCORD, id, report.say("verif_ok_title"), detail);
    }

    if settings.mfa_level == 0 {
        report.flag((DISCORD, "discord.mfa"), Severity::Critical, 10, "mfa", &[]);
    } else {
        let detail = report.say("mfa_ok_detail");
        report.approve(DISCORD, "discord.mfa", report.say("mfa_ok_title"), detail);
    }

    let id = "discord.explicit_filter";
    if settings.explicit_content_filter == ALL_MEMBERS {
        let detail = report.say("explicit_ok_detail");
        report.approve(DISCORD, id, report.say("explicit_ok_title"), detail);
    } else {
        let filter = CONTENT_FILTERS
            .get(settings.explicit_content_filter)
            .copied()
            .unwrap_or_default();
        let fix = setting(report, "explicit_fix", "explicitContentFilter", ALL_MEMBERS);
        report
            .flag(
                (DISCORD, id),
                Severity::Warning,
                4,
                "explicit",
                &[("setting", filter)],
            )
            .fix = Some(fix);
    }

    // Everybody told of every message makes any spam louder.
    if settings.default_message_notifications == ALL_MESSAGES {
        let fix = setting(
            report,
            "notif_fix",
            "defaultMessageNotifications",
            ONLY_MENTIONS.into(),
        );
        let id = "discord.default_notifications";
        report
            .flag((DISCORD, id), Severity::Info, 2, "notif", &[])
            .fix = Some(fix);
    }

    check_openness(read, report);
    check_auto_mod(read, report);
}

/// What the server shows of itself, and the rules it owes its members.
fn check_openness(read: &Read, report: &mut Report) {
    let settings = &read.server.protection;

    // The widget shows who is online, with an invitation.
    if settings.widget_enabled == Some(true) {
        let fix = Fix {
            action: "disable_widget",
            label: report.say("widget_fix"),
            payload: None,
            risky: None,
        };
        report
            .flag(
                (DISCORD, "discord.widget"),
                Severity::Info,
                3,
                "widget",
                &[],
            )
            .fix = Some(fix);
    }

    if let Some(code) = &read.server.vanity_url_code
        && !code.is_empty()
    {
        let id = "discord.vanity_url";
        report.flag(
            (DISCORD, id),
            Severity::Info,
            1,
            "vanity",
            &[("code", code)],
        );
    }

    let is_community = settings.features.iter().any(|name| name == "COMMUNITY");
    if is_community && settings.rules_channel_id.is_none() {
        let id = "discord.rules_channel";
        report.flag((DISCORD, id), Severity::Info, 2, "rules", &[]);
    }
}

fn check_auto_mod(read: &Read, report: &mut Report) {
    let Some(rules) = &read.rules else {
        report.skip("skip_automod_rules");
        return;
    };
    let on = || rules.iter().filter(|rule| rule.enabled);
    let enabled = on().count();

    let id = "discord.automod_rules";
    if enabled == 0 {
        let fix = auto_mod(report, "fix_profanity", "profanityEnabled");
        report
            .flag((DISCORD, id), Severity::Warning, 6, "automod_none", &[])
            .fix = Some(fix);
    } else {
        let detail = report.say_with(
            "automod_ok_detail",
            &[
                ("enabled", &enabled.to_string()),
                ("total", &rules.len().to_string()),
            ],
        );
        report.approve(DISCORD, id, report.say("automod_ok_title"), detail);
    }

    if !on().any(|rule| rule.trigger_type == MENTION_SPAM) {
        let fix = auto_mod(report, "fix_mentions", "mentionsEnabled");
        let id = "discord.automod_mention_raid";
        report
            .flag((DISCORD, id), Severity::Warning, 5, "mention_raid", &[])
            .fix = Some(fix);
    }
}

/// Sets one of Discord's settings.
fn setting(report: &Report, label: &str, setting: &'static str, value: usize) -> Fix {
    Fix {
        action: "discord_setting",
        label: report.say(label),
        payload: Some(Payload::Setting { setting, value }),
        risky: None,
    }
}

/// Turns on one of the bot's AutoMod filters.
fn auto_mod(report: &Report, label: &str, field: &'static str) -> Fix {
    super::modules::turn_on(report, "enable_automod_module", field, label)
}
