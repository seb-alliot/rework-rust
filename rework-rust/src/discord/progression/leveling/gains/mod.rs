//! What a message, or a minute in voice, gives to who wrote it or was there.
mod activity_coins;
mod chance;
mod cooldowns;
pub mod places;
pub mod settings;
pub(crate) mod voice;
pub(crate) mod written;

use runique::prelude::{AEngine, DbErr, tracing};

use guild_prestige::earned_points::{self, Activity};
use guild_progression::levels::xp::{self, Given};

/// Gives the XP of an activity, up to what the server allows in a day, then the prestige
/// points it is worth.
async fn give_xp(
    engine: &AEngine,
    guild_id: &str,
    (user_id, role_ids): (&str, &[String]),
    amount: i64,
    channel_id: Option<&str>,
    activity: Activity,
) -> Result<(), DbErr> {
    let given = Given {
        channel_id,
        by_activity: true,
        role_ids: Some(role_ids),
        ..Given::default()
    };
    let Some(reached) = xp::give(engine, guild_id, user_id, amount, given).await? else {
        return Ok(());
    };
    let credited = earned_points::credit(engine, guild_id, user_id, reached.gained, activity).await;
    // The XP is given all the same.
    if let Err(error) = credited {
        tracing::error!(%error, guild_id, user_id, "points de prestige non crédités");
    }
    Ok(())
}
