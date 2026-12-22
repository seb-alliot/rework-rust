//! `GET /economy/quests`: the quests of the server as the page of the game
//! lists them, with what a quest may ask for.
use runique::prelude::*;
use serde_json::{Value, json};

use super::enter;
use crate::{
    common::{format::iso_date, response::Failure},
    entities::rpg_quest::{Column, Entity},
    guild::{access::InGuild, network::data_server, quests::storage::shown},
};

/// What a quest counts, in the order the form offers it.
const OBJECTIVES: [&str; 34] = [
    "MONSTER_KILLS",
    "BOSS_KILLS",
    "RAID_ASSAULTS",
    "RAID_DAMAGE",
    "ITEMS_LOOTED",
    "FISH_CAUGHT",
    "ITEMS_CRAFTED",
    "UPGRADES_SUCCEEDED",
    "SHOP_PURCHASES",
    "BLACK_MARKET_PURCHASES",
    "COINS_SPENT",
    "ADVENTURES_COMPLETED",
    "DAILY_CLAIMS",
    "TOWER_FLOORS",
    "TOWER_MONSTER_KILLS",
    "TOWER_BOSS_KILLS",
    "SEND_MESSAGES",
    "REPLY_MESSAGES",
    "VOICE_MINUTES",
    "REACT_MESSAGES",
    "CREATE_THREADS",
    "GIVE_REP",
    "WIN_GAME",
    "EARN_COINS",
    "GIVEAWAYS_JOINED",
    "GIVEAWAYS_WON",
    "LEVEL_REACHED",
    "XP_EARNED",
    "ACTIVE_STREAK",
    "ACTIVE_DAYS",
    "INVITES",
    "TICKETS_OPENED",
    "SUGGESTIONS_SENT",
    "QUESTS_COMPLETED",
];
const SCOPES: [&str; 2] = ["MEMBER", "TEAM"];

/// A window lasts between an hour and thirty days; anything else in the
/// database is read within those bounds.
const WINDOW_HOURS: (i64, i64) = (1, 720);
const SECONDS_IN_HOUR: i64 = 3600;

/// When the window running now closes. Windows are counted from the Unix
/// epoch, so every quest of the same length closes at the same time.
fn window_end(window_hours: i32, now: DateTime<Utc>) -> NaiveDateTime {
    let hours = i64::from(window_hours).clamp(WINDOW_HOURS.0, WINDOW_HOURS.1);
    let span = hours * SECONDS_IN_HOUR;
    let end = (now.timestamp().div_euclid(span) + 1) * span;
    DateTime::from_timestamp(end, 0).map_or(now.naive_utc(), |end| end.naive_utc())
}

/// `GET /economy/quests`, members' quests before teams', then by name.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let quests = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_asc(Column::Scope)
        .order_by_asc(Column::Name)
        .all(db)
        .await?;
    let now = Utc::now();
    let quests: Vec<Value> = quests
        .iter()
        .map(|quest| {
            let mut quest_shown = shown(quest);
            quest_shown["windowEndsAt"] = iso_date(&window_end(quest.window_hours, now)).into();
            quest_shown
        })
        .collect();
    Ok(Json(json!({
        "quests": quests,
        "objectives": &OBJECTIVES[..],
        "scopes": SCOPES,
    }))
    .into_response())
}
