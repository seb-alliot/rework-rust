//! The ladder of a server, as one of its players sees it.
use runique::prelude::*;

use super::{
    Contending, Hindrance, LEAST_LEVEL,
    ratings::{Opponent, START, matched},
};
use entities_games::{
    rpg_arena_match::{Entity as Duels, Model as FoughtDuel},
    rpg_arena_record::{Entity, Model as Record},
    rpg_profile::{Column as Player, Entity as Players},
};
use guild_progression::{
    players::Playing,
    refusals::{Refusal, Stopped},
};

/// As many as a menu holds.
const MOST_OPPONENTS: usize = 25;
const SHOWN_LEADERS: usize = 10;
const SHOWN_DEFENSES: u64 = 5;

pub struct Standings {
    pub own: Record,
    /// From one.
    pub rank: usize,
    pub total: usize,
    /// The first ones of the ladder.
    pub leaders: Vec<Record>,
    pub opponents: Vec<Opponent>,
    /// The latest duels others asked against them: nothing else tells them.
    pub defenses: Vec<FoughtDuel>,
    pub hindrance: Option<Hindrance>,
}

pub async fn of(player: &impl Playing) -> Result<Standings, Stopped> {
    player.arena_opened()?;
    let (db, data_id, user_id) = (player.db(), player.data_id(), player.user_id());
    // Bot: `getArenaState` read the energy as it was last written: who came back after hours
    // was still too tired, until another screen made them recover.
    let character = player.player().await?;
    player.enlist(&[user_id]).await?;

    let ladder = search!(Entity => GuildId eq data_id, desc Rating, desc Wins).all(db);
    let least_level = player.rule(LEAST_LEVEL);
    let fighters = search!(Players =>
        GuildId eq data_id, UserId ne user_id, Level gte least_level)
    .into_select()
    .select_only()
    .columns([Player::UserId, Player::Level])
    .into_tuple::<(String, i32)>()
    .all(db);
    let defenses = search!(Duels =>
        GuildId eq data_id, OpponentId eq user_id, desc CreatedAt)
    .limit(SHOWN_DEFENSES)
    .all(db);
    let (mut ladder, fighters, defenses) = tokio::try_join!(ladder, fighters, defenses)?;

    let place = ladder.iter().position(|record| record.user_id == user_id);
    let Some(place) = place else {
        return Err(Refusal::of("rpg_err_arena_ranking_missing", &[]).into());
    };
    let own = ladder[place].clone();
    let ratings: HashMap<&str, i32> = ladder
        .iter()
        .map(|record| (record.user_id.as_str(), record.rating))
        .collect();
    // Who never fought isn't on the ladder yet: they count from where everybody starts.
    let others = fighters.into_iter().map(|(user_id, level)| Opponent {
        rating: ratings.get(user_id.as_str()).copied().unwrap_or(START),
        user_id,
        level,
    });
    let mut opponents = matched(own.rating, others.collect());
    opponents.truncate(MOST_OPPONENTS);
    let total = ladder.len();
    ladder.truncate(SHOWN_LEADERS);
    Ok(Standings {
        rank: place + 1,
        total,
        leaders: ladder,
        opponents,
        defenses,
        hindrance: player.hindrance(&character, own.last_match_at),
        own,
    })
}
