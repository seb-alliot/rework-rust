//! Who joins the server and who leaves it. An account the TypeScript bot turns away on
//! arrival (raid, account too recent) counts neither as come nor as gone.
use runique::prelude::{AEngine, tokio, tracing};
use twilight_model::user::User;

use crate::{
    consent,
    waiting::{Moment, count},
};
use base_bot::told::welcome::{self, Verdict};

#[derive(Clone, Copy)]
pub enum Coming {
    Joined,
    Left,
}

/// Counted at once, then taken back when the account was turned away: its answer may take
/// seconds, and the bot may stop meanwhile. Without an answer, nobody was turned away.
pub async fn follow(engine: &AEngine, guild_id: &str, guild: u64, user: &User, coming: Coming) {
    let moment = Moment::now();
    if user.bot || !consent::is_counted(engine, guild_id).await {
        return;
    }
    change(engine, guild, coming, 1, moment);
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    let user_id = user.id.to_string();
    tokio::spawn(async move {
        match was_refused(&guild_id, &user_id, coming).await {
            Ok(true) => change(&engine, guild, coming, -1, moment),
            Ok(false) => {}
            Err(why) => tracing::warn!(guild_id, user_id, why, "arrivée comptée sans contrôle"),
        }
    });
}

async fn was_refused(guild_id: &str, user_id: &str, coming: Coming) -> Result<bool, String> {
    match coming {
        Coming::Joined => {
            let admission = welcome::admission(guild_id, user_id).await?;
            Ok(admission.verdict == Verdict::Refused)
        }
        Coming::Left => Ok(welcome::departure(guild_id, user_id).await?.is_refused),
    }
}

fn change(engine: &AEngine, guild: u64, coming: Coming, change: i32, moment: Moment) {
    count(engine, |waiting| match coming {
        Coming::Joined => {
            waiting.server_day(guild, moment).joined += change;
            waiting.server_hour(guild, moment).joined += change;
        }
        Coming::Left => {
            waiting.server_day(guild, moment).left += change;
            waiting.server_hour(guild, moment).left += change;
        }
    });
}
