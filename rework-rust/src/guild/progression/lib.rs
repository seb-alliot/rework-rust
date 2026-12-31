//! What a member gains on a server, whatever gives it: XP and levels, coins,
//! points for their clan, progress in the quests.
//!
//! Each gain adds to what the database holds, never to a value read before:
//! two gains at the same time both count, and none counts twice.
pub mod belongings;
pub mod characters;
pub mod clans;
pub mod coins;
pub mod daily_gains;
pub mod game_rules;
pub mod game_settings;
pub mod levels;
pub mod member_gains;
pub mod objectives;
pub mod players;
pub mod purses;
pub mod quests;
pub mod refusals;
pub mod role_gifts;
pub mod silent_role_gifts;
pub mod worth;

use runique::prelude::*;

use guild_core::features;

/// Whether the module `key` runs on the server: opened, in its plan, with those
/// it needs.
pub async fn is_running(db: &ADb, guild_id: &str, key: &str) -> Result<bool, DbErr> {
    let known = features::of_server_named(db, guild_id).await?;
    Ok(known.is_some_and(|(.., running)| running.get(key) == Some(&true)))
}

/// `amount` as a column holds it.
fn as_column(amount: i64) -> i32 {
    i32::try_from(amount).unwrap_or(if amount < 0 { i32::MIN } else { i32::MAX })
}
