//! Telling that a boost begins, then that it is over, in the channel chosen for it.
//!
//! Each is claimed by a conditional write before it is sent: it is told once, whichever
//! bot sees it. A boost over before its beginning was told ends without a word.
use runique::{prelude::*, translation::Lang};

use super::{key, written_multiplier};
use crate::LEVELING;
use base_database::db::now;
use base_discord::{requests::messages, server_content::channels};
use base_redis::shared_with_bot::forget_key;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    server::servers,
};
use entities_progression::xp_boost::{Column, Entity, Model};
use guild_core::language;

pub async fn send_due(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let now = now();
    let (starting, ending) = tokio::try_join!(
        search!(Entity => StartAnnouncedAt isnull, StartsAt lte now, EndsAt gt now).all(db),
        search!(Entity => EndAnnouncedAt isnull, EndsAt lte now).all(db),
    )?;

    let mut touched: HashSet<&str> = HashSet::new();
    for (boosts, step, text_of) in [
        (&starting, Column::StartAnnouncedAt, beginning_of as TextOf),
        (&ending, Column::EndAnnouncedAt, ending_of as TextOf),
    ] {
        for boost in boosts {
            let guild_id = boost.guild_id.as_str();
            if !servers::is_still_served(guild_id).await {
                continue;
            }
            touched.insert(guild_id);
            let told = tell(engine, boost, step, now, text_of).await;
            if let Err(error) = told {
                tracing::error!(%error, guild_id, "annonce de boost en échec");
            }
        }
    }
    for guild_id in touched {
        forget_key(engine, &key(guild_id)).await;
    }
    Ok(())
}

/// What is told of a boost; `None` when nothing is.
type TextOf = fn(&Model, Lang) -> Option<String>;

fn beginning_of(boost: &Model, lang: Lang) -> Option<String> {
    let title = boost
        .label
        .clone()
        .unwrap_or_else(|| said(lang, "lvl_boost_title"));
    let multiplier = written_multiplier(boost.multiplier, lang);
    let end = format!("<t:{}:f>", boost.ends_at.and_utc().timestamp());
    let values = [("multiplier", multiplier.as_str()), ("end", end.as_str())];
    let text = said_with(lang, "lvl_boost_start", &values);
    Some(format!("### {title}\n{text}"))
}

fn ending_of(boost: &Model, lang: Lang) -> Option<String> {
    boost.start_announced_at?;
    let multiplier = written_multiplier(boost.multiplier, lang);
    let values = [("multiplier", multiplier.as_str())];
    Some(said_with(lang, "lvl_boost_end", &values))
}

async fn tell(
    engine: &AEngine,
    boost: &Model,
    step: Column,
    now: NaiveDateTime,
    text_of: TextOf,
) -> Result<(), DbErr> {
    let (db, guild_id) = (&engine.db, boost.guild_id.as_str());
    let claimed = Entity::update_many()
        .col_expr(step, Expr::value(now))
        .filter(Column::Id.eq(boost.id.as_str()))
        .filter(step.is_null())
        .exec(db)
        .await?;
    if claimed.rows_affected == 0 || !servers::runs(engine, guild_id, LEVELING).await? {
        return Ok(());
    }
    let channel_id = boost.announce_channel_id.as_deref();
    let Some(channel_id) = channel_id.filter(|id| !id.is_empty()) else {
        return Ok(());
    };
    let lang = language::spoken_on(db, guild_id).await;
    let Some(text) = text_of(boost, lang) else {
        return Ok(());
    };
    match channels::to_write_in(guild_id, channel_id).await {
        Ok(Some(_)) => {}
        Ok(None) => {
            tracing::warn!(
                guild_id,
                channel_id,
                "salon d'annonce du boost indisponible"
            );
            return Ok(());
        }
        Err(error) => {
            tracing::warn!(%error, guild_id, channel_id, "salon d'annonce du boost illisible");
            return Ok(());
        }
    }
    let sent = messages::post(channel_id, &messages::Message::text(text)).await;
    if let Err(error) = sent {
        tracing::warn!(%error, guild_id, channel_id, "annonce de boost refusée");
    }
    Ok(())
}
