//! What leads to the servers this one refuses: the invitations, the messages forwarded from
//! there or that link to them, and the tag shown beside a name.
// Bot: otherServersFilter.ts, `handleOtherServersMessage`.
mod invitations;
mod judgement;
pub mod tags;
mod texts;

use self::judgement::{OFF, Refused};
use base_discord::{
    requests::messages::Message,
    rights::permissions::{MANAGE_GUILD, MANAGE_MESSAGES},
    server_content::server::{Member, Server},
};
use discord_automod::{
    auto_sanction::{self, DELETE},
    message_filters::posted::Posted,
};
use entities_protection::raid_protection_config::Model as Settings;
use guild_discord_logs::event_channel::publish;
use guild_moderation::{applied_sanctions::by_filter::label, bot_texts::said};

/// The event of the journals.
const EVENT: &str = "automod_other_servers";

/// Whoever manages the server or its messages shares what they want.
pub fn is_free(server: &Server, member: &Member) -> bool {
    server.grants(member, MANAGE_GUILD) || server.grants(member, MANAGE_MESSAGES)
}

/// Whether the messages are looked at.
pub fn is_on(settings: &Settings) -> bool {
    settings.other_invites_mode != OFF || settings.other_forwards_mode != OFF
}

/// Removes a message that leads to a refused server and sanctions its author; `false` when
/// it stays, and the next filters judge it.
pub async fn refuse(posted: &Posted<'_>, settings: &Settings) -> bool {
    if !is_on(settings) || is_free(posted.server, posted.author) {
        return false;
    }
    let lang = posted.lang().await;
    let Some(Refused { reason, detail }) = judgement::judge(posted, settings, lang).await else {
        return false;
    };
    posted.remove().await;

    let (engine, guild_id) = (posted.engine, posted.guild_id);
    let lowered = reason.to_lowercase();
    let values = [("reason", lowered.as_str())];
    let why = said(lang, "x7_otherservers_sanction_reason", &values);
    let duration_min = settings.other_duration_min;
    let chosen = (auto_sanction::known(&settings.other_sanction), duration_min);
    let given = auto_sanction::apply(engine, guild_id, posted.author, chosen, &why).await;

    let values = [
        ("reason", reason.as_str()),
        ("user", posted.author.id()),
        ("channel", posted.channel_id),
    ];
    let title = said(lang, "x7_otherservers_log_title", &values);
    let outcome = if given.is_done && given.action != DELETE {
        let sanction = label(given.action, duration_min);
        said(
            lang,
            "x7_otherservers_log_sanction",
            &[("sanction", &sanction)],
        )
    } else {
        said(lang, "x7_otherservers_log_deleted_only", &[])
    };
    let told = Message::text(format!("{title}\n`{detail}`\n{outcome}"));
    publish(&engine.db, guild_id, EVENT, None, told).await;
    true
}
