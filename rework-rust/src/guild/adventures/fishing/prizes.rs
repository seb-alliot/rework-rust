//! What finishing a tier of the fish book gives, once (`rpgFishBookRewardService.ts`): paid
//! by the catch that ends it, or as the book opens for a tier ended before it had a reward.
use runique::prelude::*;
use runique::sea_orm::{DatabaseTransaction, TryInsertResult};

use super::FishBook;
use crate::fights::first_victory::{FirstVictory, Prize, Promise};
use base_writing::format::filled;
use entities_games::rpg_fish_book_claim::{ActiveModel, Column, Entity};
use guild_core::language;
use guild_economy::fishing::fish::ShownBookReward;
use guild_progression::{clans::contributions::source, players::Playing};

pub struct Payout {
    pub tier: &'static str,
    pub prize: Prize,
}

/// A tier the player finished, and what it gives them.
struct FinishedTier<'a> {
    reward: ShownBookReward<'a>,
    role_reason: String,
}

impl FishBook {
    /// Pays the tiers finished and not paid yet.
    pub async fn pay(&mut self, player: &impl Playing) -> Result<Vec<Payout>, DbErr> {
        let mut finished = self.tiers();
        finished.retain(|tier| tier.caught == tier.total && !self.is_claimed(tier.name));
        if finished.is_empty() {
            return Ok(Vec::new());
        }
        let lang = language::spoken_on(player.db(), player.guild_id()).await;
        let mut payouts = Vec::with_capacity(finished.len());
        for reward in self.rewards() {
            let tier = reward.tier;
            if !finished.iter().any(|finished| finished.name == tier) {
                continue;
            }
            let reason = lang.get("bot.x5_fishbook_role_reason").into_owned();
            let finished = FinishedTier {
                reward,
                role_reason: filled(reason, "tier", tier),
            };
            if let Some(prize) = finished.win(player).await? {
                payouts.push(Payout { tier, prize });
            }
        }
        // Those somebody was faster to pay are claimed too.
        let finished = finished.iter().map(|tier| tier.name.to_string());
        self.claimed.extend(finished);
        Ok(payouts)
    }
}

impl FirstVictory for FinishedTier<'_> {
    const SOURCE: &'static str = source::RPG_FISHBOOK;

    fn name(&self) -> &str {
        self.reward.tier
    }

    fn promised(&self) -> Promise<'_> {
        let reward = &self.reward;
        Promise {
            coins: reward.coin_reward,
            xp: reward.xp_reward,
            item_name: reward.item_name,
            team_points: reward.clan_points,
            role_id: reward.role_id,
            title_id: reward.title_id,
        }
    }

    fn role_reason(&self) -> String {
        self.role_reason.clone()
    }

    /// The book was just read, and only offers those that aren't.
    async fn is_taken(&self, _player: &impl Playing) -> Result<bool, DbErr> {
        Ok(false)
    }

    async fn claim(
        &self,
        transaction: &DatabaseTransaction,
        player: &impl Playing,
    ) -> Result<bool, DbErr> {
        let row = ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(player.data_id().to_string()),
            user_id: Set(player.user_id().to_string()),
            tier: Set(self.reward.tier.to_string()),
            created_at: Set(base_database::db::now()),
        };
        // The book opened twice at once: a tier is paid once to a player.
        let written = Entity::insert_many([row])
            .on_conflict_do_nothing_on([Column::GuildId, Column::UserId, Column::Tier])
            .exec_without_returning(transaction)
            .await?;
        Ok(matches!(written, TryInsertResult::Inserted(lines) if lines > 0))
    }
}
