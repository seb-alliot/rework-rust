//! The scams: the message is removed, its author sanctioned and the staff told. Those of the
//! pictures are looked for by Vision, or here while it is off.
// Bot: scamFilterService.ts, `handleScamMessage`.
mod alert;
mod pictures;

use runique::{chrono::TimeDelta, prelude::tracing, translation::Lang};
use twilight_model::{channel::message::Embed, gateway::payload::incoming::MessageCreate};

use base_discord::rights::permissions::MANAGE_MESSAGES;
use base_web::response::Failure;
use discord_automod::message_filters::posted::Posted;
use entities_protection::raid_protection_config::Model as Settings;
use guild_moderation::applied_sanctions::{
    Deed, Order, Person, Reach, apply, by_filter::warn_weight,
};
use guild_raid_protection::content::scams::{self, Detected};

/// Removes a scam and sanctions its author; `false` when the message isn't one, and the next
/// filters judge it.
pub async fn refuse(posted: &Posted<'_>, settings: &Settings) -> bool {
    if !settings.scam_filter_enabled {
        return false;
    }
    scams::keep_fresh();
    let text = text_of(posted.message);
    let is_empty = text.is_empty() && posted.message.attachments.is_empty();
    if is_empty || posted.server.grants(posted.author, MANAGE_MESSAGES) {
        return false;
    }
    let lang = posted.lang().await;
    let Some(reason) = reason_against(posted, settings, &text, lang).await else {
        return false;
    };
    let (guild_id, user_id) = (posted.guild_id, posted.author.id());
    tracing::warn!(guild_id, user_id, reason, "arnaque supprimée");
    posted.remove().await;

    if let Err(failure) = sanction(posted, settings, &reason).await {
        tracing::error!(
            ?failure,
            guild_id,
            user_id,
            "auteur d'une arnaque non sanctionné"
        );
    }
    alert::send(posted, settings, &text, lang).await;
    true
}

/// Why the message is a scam: its text, else its pictures.
async fn reason_against(
    posted: &Posted<'_>,
    settings: &Settings,
    text: &str,
    lang: Lang,
) -> Option<String> {
    if !text.is_empty()
        && let Some(found) = find(posted, settings, text).await
    {
        tracing::debug!(sign = ?found.sign, "texte d'arnaque reconnu");
        return Some(found.reason(lang));
    }
    pictures::find(posted, settings, lang).await
}

/// The text of the message, of its embeds and of those it forwards.
fn text_of(message: &MessageCreate) -> String {
    let forwarded = message.message_snapshots.iter().map(|one| &one.message);
    let forwarded = forwarded.map(|one| (&one.content, &one.embeds));
    let mut parts: Vec<&str> = Vec::new();
    for (content, embeds) in std::iter::once((&message.content, &message.embeds)).chain(forwarded) {
        parts.push(content);
        parts.extend(embeds.iter().flat_map(texts_of));
    }
    parts.retain(|part| !part.is_empty());
    parts.join("\n").trim().to_string()
}

fn texts_of(embed: &Embed) -> impl Iterator<Item = &str> {
    let texts = [&embed.title, &embed.description, &embed.url];
    texts.into_iter().filter_map(Option::as_deref)
}

/// What the traps caught is only asked for a text nothing else gives away.
async fn find(posted: &Posted<'_>, settings: &Settings, text: &str) -> Option<Detected> {
    if let Some(found) = scams::found_in(text, settings) {
        return Some(found);
    }
    let (db, guild_id) = (&posted.engine.db, posted.guild_id);
    let known = scams::known_in(db, guild_id, text, settings).await;
    known.unwrap_or_else(|error| {
        tracing::error!(%error, guild_id, "arnaques connues hors d'atteinte");
        None
    })
}

async fn sanction(posted: &Posted<'_>, settings: &Settings, reason: &str) -> Result<(), Failure> {
    let (db, guild_id) = (&posted.engine.db, posted.guild_id);
    let deed = match settings.scam_filter_action.as_str() {
        "DELETE_AND_WARN" => Deed::Warn {
            weight: warn_weight(db, guild_id).await?,
        },
        "DELETE_AND_TIMEOUT" => Deed::TimeOut {
            lasts: TimeDelta::minutes(settings.scam_filter_timeout_min.into()),
        },
        "DELETE_AND_BAN" => Deed::Ban {
            lasts: None,
            erased_seconds: 0,
        },
        // The message is gone, that is all.
        _ => return Ok(()),
    };
    let order = Order {
        guild_id,
        target: &Person::from(posted.author),
        moderator: &Person::bot().await?,
        reason,
        reason_on_discord: None,
        evidence_links: &[],
        reach: Reach::Everywhere,
    };
    apply(db, order, deed).await?;
    Ok(())
}
