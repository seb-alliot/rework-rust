//! What happens to the black markets every minute: the next opening is planned, and the one
//! that just began announced.
use std::pin::Pin;

use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::opening;
use base_database::{data_server::data_server_of, db::now};
use base_discord::requests::messages::{self, Embed, Mentions, Message};
use base_writing::format::filled;
use entities_games::{
    economy_config::{Entity as AllSettings, Model as Settings},
    rpg_black_market_session::{ActiveModel, Column, Entity},
};
use guild_core::language;
use guild_rpg::chance::{SeededRng, js_numbers::rounded};

const DARK: u32 = 0x2b2d31;
const DAY_MS: f64 = 86_400_000.0;
const MOST_DAYS_BETWEEN: i32 = 365;
const LEAST_MINUTES: i32 = 15;
const MOST_MINUTES: i32 = 24 * 60;

/// Whether this bot serves a server, and is still in it.
pub type IsOurs = for<'a> fn(&'a str) -> Pin<Box<dyn Future<Output = bool> + Send + 'a>>;

/// Goes over the servers `is_ours`. One that fails doesn't hold back the others.
pub async fn run_cycle(db: &ADb, is_ours: IsOurs) {
    let on = search!(AllSettings => Enabled eq true, BlackMarketEnabled eq true);
    let servers = match on.all(db).await {
        Ok(servers) => servers,
        Err(error) => {
            tracing::error!(%error, "réglages des marchés noirs illisibles");
            return;
        }
    };
    for settings in servers {
        let guild_id = settings.guild_id.as_str();
        // The settings a server had before it joined a network no longer count.
        if data_server_of(db, guild_id, AllSettings).await != guild_id || !is_ours(guild_id).await {
            continue;
        }
        if let Err(error) = follow(db, &settings).await {
            tracing::error!(%error, guild_id, "marché noir non suivi");
        }
    }
}

async fn follow(db: &ADb, settings: &Settings) -> Result<(), DbErr> {
    plan(db, settings).await?;
    announce(db, settings).await
}

/// Plans the next opening, once the last one is over. Counted from now and not from the
/// last one: a market turned off for months has nothing to catch up.
async fn plan(db: &ADb, settings: &Settings) -> Result<(), DbErr> {
    let guild_id = settings.guild_id.as_str();
    let now = now();
    let ahead = search!(Entity => GuildId eq guild_id, ClosesAt gt now);
    if ahead.first(db).await?.is_some() {
        return Ok(());
    }
    let days = Ord::clamp(settings.black_market_interval_days, 1, MOST_DAYS_BETWEEN);
    let minutes = settings.black_market_duration_min;
    let minutes = Ord::clamp(minutes, LEAST_MINUTES, MOST_MINUTES);
    // Between half a period and one and a half: neither the day nor the hour is known.
    let period = f64::from(days) * DAY_MS;
    let wait = period / 2.0 + SeededRng::unguessable().draw() * period;
    let opens_at = now + TimeDelta::milliseconds(rounded(wait) as i64);
    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        opens_at: Set(opens_at),
        closes_at: Set(opens_at + TimeDelta::minutes(i64::from(minutes))),
        ..Default::default()
    };
    row.insert(db).await?;
    Ok(())
}

async fn announce(db: &ADb, settings: &Settings) -> Result<(), DbErr> {
    let guild_id = settings.guild_id.as_str();
    let channel_id = settings.black_market_channel_id.as_deref();
    let channel_id = channel_id.filter(|id| !id.is_empty());
    let Some(channel_id) = channel_id.filter(|_| settings.black_market_announce != "NONE") else {
        return Ok(());
    };
    let Some(opening) = opening(db, guild_id).await? else {
        return Ok(());
    };
    if opening.announced_at.is_some() {
        return Ok(());
    }
    // Marked before it is sent: lost at worst, never sent again every minute.
    let marked = Entity::update_many()
        .col_expr(Column::AnnouncedAt, Expr::value(now()))
        .filter(Column::Id.eq(opening.id.as_str()))
        .filter(Column::AnnouncedAt.is_null())
        .exec(db)
        .await?;
    if marked.rows_affected == 0 {
        return Ok(());
    }
    let lang = language::chosen(db, guild_id).await;
    let closes = format!("<t:{}:R>", opening.closes_at.and_utc().timestamp());
    let said = |text: &str| {
        let said = lang.get(&format!("bot.{text}")).into_owned();
        filled(said, "closes", &closes)
    };
    let role_id = settings.black_market_role_id.as_deref();
    let role_id =
        role_id.filter(|id| !id.is_empty() && settings.black_market_announce == "CHANNEL_ROLE");
    let embed = Embed {
        title: said("rpg_blackmarket_announce_title"),
        description: Some(said("rpg_blackmarket_announce_desc")),
        color: DARK,
        ..Embed::default()
    };
    let message = Message {
        content: role_id.map(|id| format!("<@&{id}>")),
        mentions: role_id.map_or_else(Mentions::default, Mentions::of_role),
        ..Message::embed(embed)
    };
    if let Err(error) = messages::post(channel_id, &message).await {
        tracing::error!(%error, guild_id, "annonce du marché noir impossible");
    }
    Ok(())
}
