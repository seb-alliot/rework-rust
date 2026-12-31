//! The small games, the counting channel and the adventure.
use runique::prelude::serde_json::{Value, json};

use super::happened::Happened;
use guild_workflows::graph::catalog::{Family, label_of};

/// Nothing for a game that isn't in the catalogue: each « the game is… » would be false.
pub async fn fun_game(it: &Happened<'_>) -> Option<Value> {
    let game = it.payload["game"].as_str()?;
    let label = label_of(Family::FunGame, game);
    if label == game {
        return None;
    }
    Some(json!({
        "member": it.member("userId").await?,
        "channel": it.channel("channelId").await,
        "message": it.message("content", "userId"),
        "game": label,
        "answer": it.text("answer"),
        "isGuessNumber": game == "guess_number",
        "isEmojiRiddle": game == "emoji_riddle",
    }))
}

/// How far they counted is under `count_key`.
pub async fn counting(it: &Happened<'_>, count_key: &str) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "count": it.number(count_key),
        "channel": it.channel("channelId").await,
    }))
}

pub async fn raid(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "boss": it.text("bossName"),
        "victory": it.is("victory"),
        "xp": it.number("xp"),
        "coins": it.number("coins"),
    }))
}

pub async fn dungeon(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "dungeon": it.text("dungeonName"),
        "floors": it.number("floors"),
        "xp": it.number("xp"),
        "coins": it.number("coins"),
        "firstClear": it.is("firstClear"),
    }))
}

pub async fn fish(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "fish": it.text("fishName"),
        "rarity": it.label(Family::FishRarity, "rarity"),
        "coins": it.number("coins"),
        "xp": it.number("xp"),
        "newSpecies": it.is("newSpecies"),
    }))
}

pub async fn tower(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "floor": it.number("after"),
    }))
}

pub async fn chapter(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "chapter": it.text("chapterTitle"),
        "finished": it.is("finished"),
    }))
}

pub async fn building(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "guild": it.text("guildName"),
        "building": it.text("buildingName"),
        "level": it.number("level"),
        "cost": it.number("cost"),
    }))
}

pub async fn duel(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "opponent": it.member("opponentId").await,
        "victory": it.is("victory"),
        "rating": it.number("rating"),
        "streak": it.number("streak"),
    }))
}
