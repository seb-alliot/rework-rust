//! The coins members give each other (`transferCoins` of
//! `apps/bot/src/services/features/economyService.ts`).
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::{Condition, TransactionTrait};
use sea_query::ExprTrait;

use base_database::db::now;
use discord_shared::{
    language::{said, said_with},
    servers,
};
use entities_games::{economy_config as config, rpg_profile as player};
use guild_core::network::data_server_of;
use guild_progression::coins;

const ECONOMY: &str = "economy";

/// How the coins of a server go round.
pub struct Economy {
    /// The server that keeps the purses.
    data_id: String,
    /// Both the module and its own switch.
    pub is_on: bool,
    pub currency: String,
    most_given: i32,
    minutes_between: i32,
}

/// Who gives, to whom, and how many coins.
pub struct Transfer<'a> {
    pub giver_id: &'a str,
    pub receiver_id: &'a str,
    pub amount: i32,
}

impl Economy {
    pub async fn of(engine: &AEngine, guild_id: &str) -> Result<Self, DbErr> {
        let db = &engine.db;
        let data_id = data_server_of(db, guild_id, config::Entity).await;
        let (is_running, saved) = tokio::try_join!(
            servers::runs(engine, guild_id, ECONOMY),
            search!(config::Entity => GuildId eq data_id.as_str()).first(db),
        )?;
        Ok(match saved {
            Some(saved) => Self {
                data_id,
                is_on: is_running && saved.enabled,
                currency: saved.currency_emoji,
                most_given: saved.max_transfer_amount,
                minutes_between: saved.transfer_cooldown_min,
            },
            // A server that set nothing up hasn't opened its economy.
            None => Self {
                data_id,
                is_on: false,
                currency: "🪙".to_string(),
                most_given: 5000,
                minutes_between: 15,
            },
        })
    }

    /// Moves the coins, all or none of them; gives why it is refused, `None` once done.
    /// The balance and the wait are checked again as the coins are taken: of two gifts
    /// sent at once, the second is refused.
    pub async fn transfer(
        &self,
        db: &ADb,
        sent: &Transfer<'_>,
        lang: Lang,
    ) -> Result<Option<String>, DbErr> {
        let amount = sent.amount;
        if amount > self.most_given {
            let most = self.most_given.to_string();
            let values = [("max", most.as_str()), ("emoji", self.currency.as_str())];
            return Ok(Some(said_with(lang, "eco_err_transfer_max", &values)));
        }
        let (balance, last_transfer) = self.purse(db, sent.giver_id).await?;
        if balance < amount {
            return Ok(Some(too_poor(balance, lang)));
        }
        let given_at = now();
        let wait = TimeDelta::minutes(i64::from(self.minutes_between));
        let left = last_transfer.map(|last| wait - (given_at - last));
        if let Some(left) = left.filter(|left| *left > TimeDelta::zero()) {
            const MINUTE: i64 = 60_000;
            let minutes = (left.num_milliseconds() + MINUTE - 1) / MINUTE;
            let minutes = Ord::max(1, minutes).to_string();
            let values = [("minutes", minutes.as_str())];
            return Ok(Some(said_with(lang, "eco_err_transfer_cooldown", &values)));
        }

        let transaction = db.begin().await?;
        let taken = player::Entity::update_many()
            .col_expr(
                player::Column::Balance,
                Expr::col(player::Column::Balance).sub(amount),
            )
            .col_expr(player::Column::LastTransferAt, Expr::value(given_at))
            .col_expr(player::Column::UpdatedAt, Expr::value(given_at))
            .filter(player::Column::GuildId.eq(self.data_id.as_str()))
            .filter(player::Column::UserId.eq(sent.giver_id))
            .filter(player::Column::Balance.gte(amount))
            .filter(
                Condition::any()
                    .add(player::Column::LastTransferAt.is_null())
                    .add(player::Column::LastTransferAt.lte(given_at - wait)),
            )
            .exec(&transaction)
            .await?;
        if taken.rows_affected > 0 {
            let (receiver_id, amount) = (sent.receiver_id, i64::from(amount));
            coins::give(&transaction, &self.data_id, receiver_id, amount).await?;
            transaction.commit().await?;
            return Ok(None);
        }
        transaction.rollback().await?;
        let (balance, _) = self.purse(db, sent.giver_id).await?;
        Ok(Some(if balance < amount {
            too_poor(balance, lang)
        } else {
            said(lang, "eco_err_transfer_busy")
        }))
    }

    /// What the member has, and when they last gave some.
    async fn purse(&self, db: &ADb, user_id: &str) -> Result<(i32, Option<NaiveDateTime>), DbErr> {
        let data_id = self.data_id.as_str();
        let purse = search!(player::Entity => GuildId eq data_id, UserId eq user_id)
            .into_select()
            .select_only()
            .columns([player::Column::Balance, player::Column::LastTransferAt])
            .into_tuple()
            .one(db)
            .await?;
        Ok(purse.unwrap_or_default())
    }
}

fn too_poor(balance: i32, lang: Lang) -> String {
    let balance = balance.to_string();
    said_with(
        lang,
        "eco_err_balance_insufficient",
        &[("balance", &balance)],
    )
}
