//! What is sent brought back to what the bot understands, setting by setting.
use runique::prelude::serde_json::{Map, Value, json};

use crate::sent_values::{change as read_as, clamp, ids, known_or_usual, sanction_length};
use base_writing::{
    format::{is_discord_id, strings_in},
    sent_values::{clamped, number},
};
use entities_protection::raid_protection_config as settings;
use forms_file_filters::file_lists::{GROUPS, extensions_in};

/// The sanctions a filter gives by itself.
const SANCTIONS: [&str; 7] = [
    "DELETE", "WARN", "TIMEOUT", "KICK", "SOFTBAN", "BAN", "JAIL",
];

/// An account can't be asked to be older than ten years: Discord wasn't there.
const OLDEST_IN_MONTHS: f64 = 120.0;

const OLDEST_IN_DAYS: f64 = 3650.0;

/// A day, in minutes: a newcomer can't be left longer in front of the captcha.
const LONGEST_CAPTCHA: f64 = 1440.0;

/// The sanctions that may be followed by a cleanup.
const CLEANED_UP_AFTER: [&str; 6] = ["BAN", "TEMP_BAN", "SOFTBAN", "KICK", "JAIL", "TIMEOUT"];

/// How many invites a server may keep; without any limit, null.
const INVITE_LIMITS: [i64; 3] = [999, 990, 950];

/// Brings what is `sent` back to what the bot understands. `saved`: the settings
/// before.
pub(super) fn correct_sent_settings(sent: &mut Map<String, Value>, saved: &settings::Model) {
    let modes = ["OFF", "BLACKLIST", "WHITELIST"];
    let choices: [(&str, &[&str], &str); 16] = [
        ("accountAgeMinUnit", &["DAYS", "MONTHS"], "DAYS"),
        (
            "accountAgeAction",
            &["ALERT", "KICK", "BAN", "JAIL", "TEMPBAN"],
            "KICK",
        ),
        ("rolePersistMode", &["ALL", "LIST"], "ALL"),
        ("otherInvitesMode", &modes, "OFF"),
        ("otherForwardsMode", &modes, "OFF"),
        ("otherTagsMode", &modes, "OFF"),
        ("fileFilterMode", &modes, "OFF"),
        (
            "otherFriendInvites",
            &["FOLLOW", "ALLOW", "BLOCK"],
            "FOLLOW",
        ),
        ("otherSanction", &SANCTIONS, "DELETE"),
        ("fileSanction", &SANCTIONS, "DELETE"),
        ("visionSanction", &SANCTIONS, "TIMEOUT"),
        ("captchaTrigger", &["ALWAYS", "AUTO", "SMART"], "ALWAYS"),
        ("captchaMode", &["IMAGE", "KEYPAD", "VOICE"], "IMAGE"),
        ("reportsGrouping", &["OFF", "TARGET", "WINDOW"], "TARGET"),
        (
            "reportsNotifyReporter",
            &["OFF", "HANDLED", "VERDICT", "DETAILED"],
            "VERDICT",
        ),
        (
            "reportsAbuseAction",
            &["OFF", "FLAG", "BLOCK", "WARN", "TIMEOUT"],
            "OFF",
        ),
    ];
    for (name, known, usual) in choices {
        read_as(sent, name, |value| known_or_usual(value, known, usual));
    }

    let unit = sent.get("accountAgeMinUnit").and_then(Value::as_str);
    let oldest = if unit.unwrap_or(&saved.account_age_min_unit) == "MONTHS" {
        OLDEST_IN_MONTHS
    } else {
        OLDEST_IN_DAYS
    };
    clamp(sent, "accountAgeMinValue", 1.0, oldest);
    clamp(sent, "rolePersistMaxDays", 1.0, 365.0);
    for name in ["accountAgeWhitelist", "rolePersistRoleIds"] {
        read_as(sent, name, ids);
    }
    for name in ["otherDurationMin", "fileDurationMin", "visionDurationMin"] {
        read_as(sent, name, sanction_length);
    }

    correct_reports(sent);
    correct_captcha(sent, &saved.guild_id);

    // Servers are only taken out here: one is added from its invitation.
    let known = saved.other_servers.as_deref().unwrap_or_default();
    read_as(sent, "otherServers", |servers| {
        let kept = strings_in(servers).filter(|server| known.iter().any(|known| known == server));
        json!(kept.collect::<Vec<_>>())
    });
    read_as(sent, "fileGroups", |groups| {
        let kept = strings_in(groups).filter(|group| GROUPS.iter().any(|(name, _)| name == group));
        json!(kept.collect::<Vec<_>>())
    });
    read_as(sent, "fileExtensions", |extensions| {
        let written = match extensions {
            Value::String(text) => text.clone(),
            list => strings_in(list).collect::<Vec<_>>().join(","),
        };
        json!(extensions_in(&written))
    });
    read_as(sent, "sanctionCleanupTypes", |types| {
        let sent: Vec<&str> = strings_in(types).collect();
        let kept = CLEANED_UP_AFTER.iter().filter(|kind| sent.contains(kind));
        json!(kept.collect::<Vec<_>>())
    });
    read_as(sent, "inviteAutoLimit", |limit| {
        let limit = number(Some(limit)).map(|limit| limit as i64);
        json!(limit.filter(|limit| INVITE_LIMITS.contains(limit)))
    });
}

/// How the reports of the members are grouped, and what is made of those who
/// abuse them.
fn correct_reports(sent: &mut Map<String, Value>) {
    let numbers = [
        ("reportsGroupingWindowH", 1..=720, 24),
        ("reportsAbuseThreshold", 1..=50, 3),
        ("reportsAbuseWindowDays", 1..=365, 30),
    ];
    for (name, limits, usual) in numbers {
        read_as(sent, name, |value| {
            json!(clamped(Some(value), limits, usual))
        });
    }
    for name in ["reportsTrustedRoleId", "reportsModRoleId"] {
        read_as(sent, name, |role| {
            json!(role.as_str().filter(|role| is_discord_id(role)))
        });
    }
}

fn correct_captcha(sent: &mut Map<String, Value>, guild_id: &str) {
    clamp(sent, "captchaTimeoutMinutes", 1.0, LONGEST_CAPTCHA);
    read_as(sent, "captchaReminderDays", |days| {
        let mut kept: Vec<i64> = Vec::new();
        for day in days.as_array().into_iter().flatten() {
            let day = number(Some(day)).filter(|day| day.fract() == 0.0);
            if let Some(day) = day.map(|day| day as i64)
                && (0..=6).contains(&day)
                && !kept.contains(&day)
            {
                kept.push(day);
            }
        }
        json!(kept)
    });
    // The role everyone has can be neither given nor taken back.
    for name in ["captchaUnverifiedRoleId", "captchaVerifiedRoleId"] {
        read_as(sent, name, |role| {
            json!(role.as_str().filter(|role| *role != guild_id))
        });
    }
}
