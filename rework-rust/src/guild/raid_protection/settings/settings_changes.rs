//! The settings as sent, checked and saved.
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Map, Value},
        *,
    },
};

use super::{corrections::correct_sent_settings, of_server, shown_settings::shown_settings};
use crate::{Doing, enter, sent_values::fields_of};
use base_database::whole_row::changed_row;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{
    request::JsonBody,
    response::{Failure, answer_of},
};
use entities_protection::raid_protection_config as settings;
use guild_core::{
    access::{InGuild, Own},
    journal,
};

/// The settings the dashboard may change: neither the locks nor the level of
/// alert, which act on Discord.
const CHANGEABLE: [&str; 95] = [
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
    "captchaReminderDays",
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
    "reportsGrouping",
    "reportsGroupingWindowH",
    "reportsThreads",
    "reportsNotifyReporter",
    "reportsTrustedRoleId",
    "reportsModRoleId",
    "reportsAbuseAction",
    "reportsAbuseThreshold",
    "reportsAbuseWindowDays",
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
    "jailNicknameLock",
    "sanctionCleanupTypes",
    "sanctionCleanupMessages",
    "sanctionCleanupInvites",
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
    "inviteAutoLimit",
];

/// `PATCH /raid-protection`: the settings sent, the others staying as they are.
pub async fn configure(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    check_write(&engine.db, &member).await?;
    let sent = fields_of(body);
    let settings = change(&engine, &member, sent).await?;
    Ok(answer_of("config", shown_settings(&settings)))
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

/// Refuses a member who may not change the settings.
pub async fn check_write(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, Doing::Writing).await
}

/// Once a form has changed the row: the bot reads it again, and the journal
/// says who did it.
pub async fn tell_settings_changed(engine: &AEngine, member: &InGuild) {
    let action = "Mise à jour de la configuration de protection anti-raid";
    tell_changed(engine, member, action).await;
}

/// The same for `action`, another change of the protection.
pub(crate) async fn tell_changed(engine: &AEngine, member: &InGuild, action: &str) {
    forget_server_at_once(engine, &member.guild_id).await;
    journal::note(
        &engine.db,
        member,
        journal::Entry {
            module: "RaidProtection",
            action,
            details: "",
            kind: "Manuel",
            channel_id: None,
        },
    )
    .await;
}
