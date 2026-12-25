//! The settings as sent, checked and saved.
use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::{of_server, shown_settings::settings_as_json};
use crate::{
    Doing, enter,
    sent_values::{change as read_as, clamp, ids, known_or_usual, sanction_length},
};
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::whole_row::changed_row,
        web::{request::JsonBody, response::Failure},
        writing::format::strings_in,
    },
};
use entities_protection::raid_protection_config as settings;
use forms_file_filters::file_lists::{GROUPS, extensions_in};
use guild_core::{
    access::{InGuild, Own},
    journal,
};

/// The settings the dashboard may change: neither the locks nor the level of
/// alert, which act on Discord.
const CHANGEABLE: [&str; 80] = [
    "captchaEnabled",
    "captchaChannelId",
    "captchaUnverifiedRoleId",
    "captchaVerifiedRoleId",
    "captchaTimeoutMinutes",
    "captchaMaxAttempts",
    "captchaFailAction",
    "captchaLogChannelId",
    "captchaMode",
    "captchaVoiceChannelId",
    "captchaVoiceQueueLimit",
    "captchaVoiceLocale",
    "captchaTrigger",
    "captchaUseServerIcon",
    "antiRaidEnabled",
    "antiRaidJoinThreshold",
    "antiRaidJoinWindowSec",
    "antiRaidAction",
    "antiRaidAlertChannelId",
    "antiRaidAutoDisableMinutes",
    "accountAgeGuardEnabled",
    "accountAgeMinValue",
    "accountAgeMinUnit",
    "accountAgeAction",
    "accountAgeAlertChannelId",
    "accountAgeMessage",
    "accountAgeWhitelist",
    "joinLockKick",
    "joinLockMessage",
    "reportsEnabled",
    "reportsChannelId",
    "reportsCooldownSec",
    "reportsAnonymous",
    "tagRoleEnabled",
    "tagRoleId",
    "rolePersistEnabled",
    "rolePersistMode",
    "rolePersistRoleIds",
    "rolePersistMaxDays",
    "rolePersistStaff",
    "scamFilterEnabled",
    "scamFilterAction",
    "scamFilterTimeoutMin",
    "scamFilterCustomDomains",
    "scamFilterWhitelist",
    "scamFilterAlertChannelId",
    "scamImageFilterEnabled",
    "scamQrFilterEnabled",
    "scamQrTrustedMessages",
    "scamOcrEnabled",
    "visionEnabled",
    "visionSanction",
    "visionDurationMin",
    "visionReviewChannelId",
    "visionNotifyMember",
    "visionUncertainDelete",
    "jailRoleId",
    "jailChannelId",
    "jailStripRoles",
    "discordQuarantineSyncEnabled",
    "otherInvitesMode",
    "otherFriendInvites",
    "otherForwardsMode",
    "otherTagsMode",
    "otherServers",
    "otherSanction",
    "otherDurationMin",
    "fileFilterMode",
    "fileGroups",
    "fileExtensions",
    "fileRejectCorrupted",
    "fileSanction",
    "fileDurationMin",
    "inviteGuardEnabled",
    "inviteRequireUnitary",
    "inviteValidationEnabled",
    "inviteSpamThreshold",
    "inviteSpamWindowSec",
    "inviteAlertChannelId",
    "inviteBypassRoleIds",
];

/// The sanctions a filter gives by itself.
const SANCTIONS: [&str; 7] = [
    "DELETE", "WARN", "TIMEOUT", "KICK", "SOFTBAN", "BAN", "JAIL",
];

/// An account can't be asked to be older than ten years: Discord wasn't there.
const OLDEST_IN_MONTHS: f64 = 120.0;

const OLDEST_IN_DAYS: f64 = 3650.0;

/// `PATCH /raid-protection`: the settings sent, the others staying as they are.
pub async fn configure(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    check_write(&engine.db, &member).await?;
    let sent = body.as_object().cloned().unwrap_or_default();
    let settings = change(&engine, &member, sent).await?;
    Ok(Json(json!({ "config": settings_as_json(&settings) })).into_response())
}

/// Changes the settings `sent`, by the names of the bot. After `check_write`.
pub async fn change(
    engine: &AEngine,
    member: &InGuild,
    mut sent: Map<String, Value>,
) -> Result<settings::Model, Failure> {
    let row = of_server(&engine.db, &member.guild_id).await?;
    sent.retain(|name, _| CHANGEABLE.contains(&name.as_str()));
    correct_sent_settings(&mut sent, &row);
    let settings = changed_row(&row, &sent)?.update(&engine.db).await?;
    tell_settings_changed(engine, member).await;
    Ok(settings)
}

/// Brings what is `sent` back to what the bot understands. `saved`: the settings
/// before.
fn correct_sent_settings(sent: &mut Map<String, Value>, saved: &settings::Model) {
    let modes = ["OFF", "BLACKLIST", "WHITELIST"];
    let choices: [(&str, &[&str], &str); 12] = [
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
}

/// Refuses a member who may not change the settings.
pub async fn check_write(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, Doing::Writing).await
}

/// Once a form has changed the row: the bot reads it again, and the journal
/// says who did it.
pub async fn tell_settings_changed(engine: &AEngine, member: &InGuild) {
    forget_server_at_once(engine, &member.guild_id).await;
    journal::note(
        &engine.db,
        member,
        journal::Entry {
            module: "RaidProtection",
            action: "Mise à jour de la configuration de protection anti-raid",
            details: "",
            kind: "Manuel",
            channel_id: None,
        },
    )
    .await;
}
