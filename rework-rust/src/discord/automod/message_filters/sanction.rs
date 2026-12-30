//! What a filter costs: the channel is told, the message is kept as a proof, the journals
//! tell of it, then the member is warned or silenced.
// Bot: autoModService.ts, `applySanction`.
use runique::{
    chrono::TimeDelta,
    prelude::{serde_json, tracing},
    translation::Lang,
};

use super::posted::Posted;
use crate::{
    admin_lock::notices::{field, red},
    failed,
};
use base_discord::{
    requests::messages::{Mentions, Message},
    server_content::channels,
};
use discord_shared::failures::Failed;
use guild_core::staff_server::{self, Alert};
use guild_discord_logs::event_channel::publish;
use guild_moderation::{
    applied_sanctions::{Deed, Order, Person, Reach, apply, by_filter::warn_weight},
    bot_texts::said,
};
use guild_tickets::cycle::{
    NotDone,
    transcript_writing::{MESSAGES, address_of, write_these},
};

/// The event of the journals.
const EVENT: &str = "automod_sanction";
const PREFIX: &str = "[AutoMod] ";
const TIMEOUT: TimeDelta = TimeDelta::minutes(10);

/// `action` is `DELETE_ONLY`, `WARN`, `DELETE_AND_WARN` or `TIMEOUT`.
pub async fn give(
    posted: &Posted<'_>,
    action: &str,
    reason: &str,
    lang: Lang,
) -> Result<(), Failed> {
    let short_reason = reason.replacen(PREFIX, "", 1);
    // Before the rest: what fails below doesn't keep it from the automations.
    posted.announce(
        &short_reason,
        match action {
            "TIMEOUT" => "TIMEOUT",
            "DELETE_ONLY" => "DELETE",
            _ => "WARN",
        },
    );
    if action != "DELETE_ONLY" {
        let values = [
            ("userId", posted.author.id()),
            ("reason", short_reason.as_str()),
        ];
        let notice = Message::text(said(lang, "y2_am_removed_notice", &values));
        let notice = notice.notifying(Mentions::of_member(posted.author.id()));
        posted.say_for_a_moment(notice).await;
    }

    let guild_id = posted.guild_id;
    let db = &posted.engine.db;
    let is_warned = matches!(action, "WARN" | "DELETE_AND_WARN");
    let is_sanctioned = is_warned || action == "TIMEOUT";
    let mut links = Vec::new();
    if is_sanctioned {
        match proof_of(posted).await {
            Ok(transcript_id) => links.push(address_of(&transcript_id)),
            Err(why) => tracing::warn!(%why, guild_id, "message filtré non transcrit"),
        }
    }
    tell_staff(posted, action, reason, lang).await;
    if !is_sanctioned {
        return Ok(());
    }

    let deed = if is_warned {
        let weight = warn_weight(db, guild_id).await?;
        Deed::Warn { weight }
    } else {
        Deed::TimeOut { lasts: TIMEOUT }
    };
    let bot = Person::bot().await.map_err(failed)?;
    let order = Order {
        guild_id,
        target: &Person::from(posted.author),
        moderator: &bot,
        reason,
        reason_on_discord: None,
        evidence_links: &links,
        reach: Reach::Everywhere,
    };
    apply(db, order, deed).await.map_err(failed)?;
    Ok(())
}

/// The message alone, as a transcript.
async fn proof_of(posted: &Posted<'_>) -> Result<String, NotDone> {
    let channel = channels::read(posted.channel_id).await?;
    let channel = channel.ok_or_else(|| NotDone::Failed("salon introuvable".to_string()))?;
    let message = serde_json::to_value(&posted.message.message)
        .map_err(|error| NotDone::Failed(error.to_string()))?;
    let (db, guild_id) = (&posted.engine.db, posted.guild_id);
    write_these(db, &channel, guild_id, MESSAGES, (&[message], &[])).await
}

/// The journal of the server, then that of the staff's own.
async fn tell_staff(posted: &Posted<'_>, action: &str, reason: &str, lang: Lang) {
    let text = |key: &str| said(lang, &format!("y2_am_{key}"), &[]);
    let user_id = posted.author.id();
    let author = format!("{} (<@{user_id}>)", posted.author.user.tag());
    let channel = format!("<#{}>", posted.channel_id);
    let description = said(lang, "y2_am_sanction_desc", &[("userId", user_id)]);
    let mut embed = red(text("sanction_title"), Some(description));
    embed.fields = vec![
        field(text("field_user"), &author, true),
        field(text("field_action"), action, true),
        field(text("field_reason"), reason, false),
        field(text("field_channel"), &channel, true),
    ];
    let (db, guild_id) = (&posted.engine.db, posted.guild_id);
    publish(db, guild_id, EVENT, None, Message::embed(embed.clone())).await;
    staff_server::tell(db, guild_id, Alert::Moderation, embed).await;
}
