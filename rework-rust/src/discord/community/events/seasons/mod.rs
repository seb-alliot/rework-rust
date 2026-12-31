//! The seasons: a day opened in the advent calendar, an egg picked up, and what both give.
pub mod calendar;
pub mod cycle;
pub mod eggs;

use runique::{
    prelude::{serde_json::Value, *},
    translation::Lang,
};

use base_discord::server_content::server::Member;
use discord_shared::{
    language::{said, said_with},
    server::servers::runs,
};
use guild_progression::{
    levels::xp::LEVELING,
    member_gains::{self, Gains},
    role_gifts,
};

const ECONOMY: &str = "economy";

/// What the day or the egg gives: the coins of the adventure, or the experience of the
/// levels.
struct Reward {
    is_xp: bool,
    amount: i64,
}

impl Reward {
    /// Nothing on a server that turned off what it would give: the balance would show
    /// nowhere.
    async fn payable(
        engine: &AEngine,
        guild_id: &str,
        kind: &str,
        amount: i32,
    ) -> Result<Self, DbErr> {
        let is_xp = kind == "XP";
        let module = if is_xp { LEVELING } else { ECONOMY };
        let is_paid = amount > 0 && runs(engine, guild_id, module).await?;
        Ok(Self {
            is_xp,
            amount: if is_paid { amount.into() } else { 0 },
        })
    }

    async fn pay(&self, engine: &AEngine, guild_id: &str, user_id: &str, channel_id: Option<&str>) {
        let gains = if self.is_xp {
            Gains {
                xp: self.amount,
                ..Gains::default()
            }
        } else {
            Gains {
                coins: self.amount,
                ..Gains::default()
            }
        };
        member_gains::give(engine, guild_id, user_id, gains, channel_id).await;
    }

    /// As the member reads it; `None` for nothing.
    fn told(&self, lang: Lang) -> Option<String> {
        let key = if self.is_xp {
            "season_reward_xp"
        } else {
            "season_reward_coins"
        };
        let amount = self.amount.to_string();
        let told = || format!("**{}**", said_with(lang, key, &[("amount", &amount)]));
        (self.amount > 0).then(told)
    }
}

/// Gives the role of who went to the end; gives the line that says so.
async fn give_role(
    db: &ADb,
    guild_id: &str,
    member: &Member,
    role_id: Option<&str>,
    lang: Lang,
) -> Option<String> {
    let role_id = role_id?;
    let reason = said(lang, "y6_seasonal_role_reason");
    match role_gifts::give(db, guild_id, member.id(), role_id, None, &reason).await {
        Ok(true) => {
            let role = format!("<@&{role_id}>");
            Some(said_with(lang, "season_role_granted", &[("role", &role)]))
        }
        Ok(false) => None,
        Err(error) => {
            tracing::warn!(?error, guild_id, role_id, "rôle de saison non donné");
            None
        }
    }
}

/// A number of the settings, always there once they are read.
fn whole(settings: &Value, name: &str) -> i32 {
    let number = settings[name].as_i64();
    number
        .and_then(|number| i32::try_from(number).ok())
        .unwrap_or(0)
}
