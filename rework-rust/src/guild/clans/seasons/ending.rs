//! What follows the end of a season: the open bets given back, the debts kept,
//! the winners named and rewarded, then told of.
use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    announcements::{self, Told},
    bettors, leaders,
};
use crate::{
    bets::refunds::refund_open_bets,
    settings::{ServerClans, ShownSettings, settings_as_json},
};
use base_database::db::now;
use entities_servers::guild;
use guild_core::language::spoken_on;
use guild_progression::clans::{debts, member_points::tell_changed};
use leaders::Results;

pub(super) struct Ending {
    pub engine: AEngine,
    /// The server on Discord, whose settings these are.
    pub guild_id: String,
    /// The one whose clans it uses.
    pub data_id: String,
    pub ended: i32,
    pub next: i32,
}

/// Keeps what everyone owes, for the end to be called off, then forgets it on a
/// server that starts each season without debts.
async fn close_debts(db: &ADb, data_id: &str, season: i32, forgets: bool) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    debts::keep_of_season(&transaction, data_id, season).await?;
    if forgets {
        debts::clear_all(&transaction, data_id).await?;
    }
    transaction.commit().await
}

/// Writes who won: their clans have the bonuses of the season that opens.
pub(super) async fn save_winners(
    db: &ADb,
    guild_id: &str,
    winners: Option<String>,
) -> Result<(), DbErr> {
    guild::Entity::update_many()
        .set(guild::ActiveModel {
            last_winning_clan_id: Set(winners),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(guild::Column::Id.eq(guild_id))
        .exec(db)
        .await?;
    Ok(())
}

impl Ending {
    pub async fn run(self) -> Result<(), DbErr> {
        let db = &self.engine.db;
        let settings = guild::Entity::find_by_id(self.guild_id.as_str())
            .into_partial_model::<ServerClans>()
            .one(db)
            .await?;
        let Some(settings) = settings else {
            return Ok(());
        };
        let settings = settings_as_json(&settings);
        // Before anything is counted: what is at stake belongs to the season.
        let refunded = refund_open_bets(db, &self.guild_id, &self.data_id).await?;
        let forgets = settings.bet_debt_reset_on_season;
        close_debts(db, &self.data_id, self.ended, forgets).await?;
        debts::tell_changed(&self.guild_id);

        let lang = spoken_on(db, &self.guild_id).await;
        let results = Results::read(db, &self.data_id, self.ended).await?;
        if results.clans.is_empty() {
            refunded.show(db, &lang).await;
            return Ok(());
        }
        let winners: Vec<&str> = results
            .winners()
            .iter()
            .map(|clan| clan.id.as_str())
            .collect();
        let winners = (!winners.is_empty()).then(|| winners.join(","));
        save_winners(db, &self.guild_id, winners).await?;
        tell_changed(&self.engine, &self.guild_id).await;

        // The season is over in the database: what Discord refuses from here on
        // changes nothing of it.
        refunded.show(db, &lang).await;
        if settings.clan_reward_leader_role {
            self.crown(&results, &lang).await;
        }
        let laureates = bettors::reward(db, &self, &settings, &lang).await;
        let laureates = laureates.unwrap_or_else(|error| {
            let guild_id = &self.guild_id;
            tracing::error!(%error, guild_id, "primes des parieurs non versées");
            Vec::new()
        });
        if !laureates.is_empty() {
            tell_changed(&self.engine, &self.guild_id).await;
        }
        self.announce(&settings, &results, &laureates, &lang).await;
        Ok(())
    }

    /// The role of the leaders goes from those of the last season to those of this
    /// one.
    async fn crown(&self, results: &Results, lang: &Lang) {
        let season = ToString::to_string(&self.ended);
        let reason = lang.get("bot.x3_clan_season_leader_reset_reason");
        let reason = reason.replace("{season}", &season);
        leaders::take_back(&self.guild_id, &results.clans, &reason).await;
        for clan in &results.clans {
            let first = results.leaders.get(&clan.id);
            let (Some(role_id), Some(first)) = (&clan.leader_role_id, first) else {
                continue;
            };
            let reason = lang.get("bot.x3_clan_season_leader_reason");
            let reason = reason
                .replace("{clan}", &clan.name)
                .replace("{season}", &season);
            leaders::give(&self.guild_id, role_id, &first.user_ids, &reason).await;
        }
    }

    async fn announce(
        &self,
        settings: &ShownSettings<'_>,
        results: &Results,
        laureates: &[bettors::Rewarded],
        lang: &Lang,
    ) {
        let told = Told {
            guild_id: &self.guild_id,
            ended: self.ended,
            next: self.next,
            settings,
            results,
            laureates,
            lang,
        };
        announcements::post(&told).await;
    }
}
