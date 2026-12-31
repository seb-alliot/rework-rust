//! Who joins the server and who leaves it. An account turned away on arrival (raid, account
//! too recent) counts neither as come nor as gone.
use runique::prelude::{AEngine, serde_json, tokio};
use twilight_model::{guild::Member as Newcomer, user::User};

use crate::{
    consent,
    waiting::{Moment, count},
};
use base_discord::server_content::server::Member;
use guild_raid_protection::arrivals;

#[derive(Clone, Copy)]
enum Coming {
    Joined,
    Left,
}

/// Counted at once, then taken back when the account was turned away: its answer may take
/// seconds, and the bot may stop meanwhile. Without an answer, nobody was turned away.
/// `newcomer` describes who joins, `None` for who leaves.
pub async fn follow(
    engine: &AEngine,
    guild_id: &str,
    guild: u64,
    user: &User,
    newcomer: Option<&Newcomer>,
) {
    let coming = match newcomer {
        Some(_) => Coming::Joined,
        None => Coming::Left,
    };
    let moment = Moment::now();
    if user.bot || !consent::is_counted(engine, guild_id).await {
        return;
    }
    change(engine, guild, coming, 1, moment);
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    let user_id = user.id.to_string();
    // As described everywhere else.
    let newcomer = newcomer.and_then(|newcomer| serde_json::to_value(newcomer).ok());
    let newcomer = newcomer.and_then(|newcomer| serde_json::from_value::<Member>(newcomer).ok());
    tokio::spawn(async move {
        let is_refused = match &newcomer {
            Some(newcomer) => !arrivals::admitted(&engine, &guild_id, newcomer).await,
            None => arrivals::was_refused(&guild_id, &user_id).await,
        };
        if is_refused {
            change(&engine, guild, coming, -1, moment);
        }
    });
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
