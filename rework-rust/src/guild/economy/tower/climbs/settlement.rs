//! The end of a climb: the shards kept, the record, the milestones (`settleRun`).
use runique::chrono::{Datelike, Days, NaiveTime};
use runique::prelude::*;
use runique::sea_orm::{ActiveValue::Unchanged, DatabaseTransaction, TransactionTrait};

use super::{
    ACTIVE, Mode, UnderWay,
    ending::{Ending, Milestone, Settlement},
    ghosts::best_piece,
    record::NewRecord,
    unreadable,
};
use crate::tower::prizes;
use base_database::db::now;
use entities_games::{
    rpg_tower_profile as climber, rpg_tower_reward as reward, rpg_tower_run as run,
};
use guild_progression::players::Playing;
use guild_rpg::{
    chance::js_numbers::rounded,
    tower::{
        engine::rooms_explored,
        numbers::{
            daily::streak_bonus,
            shards::{Outcome, kept_shards, under_weekly_cap},
        },
    },
};

/// What the climber received.
struct Paid {
    granted: f64,
    streak_bonus: f64,
    is_best: bool,
    is_server_record: bool,
    milestones: Vec<reward::Model>,
}

/// The weeks of the shards start on Monday, in UTC on every server.
fn week_start(at: NaiveDateTime) -> NaiveDateTime {
    let monday = at.date() - Days::new(at.weekday().num_days_from_monday().into());
    monday.and_time(NaiveTime::MIN)
}

impl UnderWay {
    /// Closes the climb, once: whoever comes second only reads what the first one paid.
    pub(super) async fn settle(
        &self,
        player: &impl Playing,
        ending: Ending,
        is_expired: bool,
    ) -> Result<Settlement, DbErr> {
        let db = player.db();
        let is_clan = self.mode() == Mode::Clan;
        let kept = self.kept(ending);
        let transaction = db.begin().await?;
        let is_closed = self.close(&transaction, ending, kept).await?;
        let paid = if is_closed && !is_clan {
            Some(self.pay(&transaction, kept).await?)
        } else {
            None
        };
        transaction.commit().await?;

        let mut settlement = self.summary(ending, is_expired);
        if !is_closed {
            settlement.already_settled = true;
            if !is_clan {
                self.read_again(db, &mut settlement).await?;
            }
            return Ok(settlement);
        }
        let Some(paid) = paid else {
            return Ok(settlement);
        };
        let lost = self.climb.shards - kept;
        match ending {
            Ending::Dead => settlement.lost_to_death = lost,
            Ending::Left => settlement.lost_to_leave = lost,
        }
        settlement.shards = paid.granted;
        settlement.streak_bonus = paid.streak_bonus;
        settlement.lost_to_cap = kept + paid.streak_bonus - paid.granted;
        settlement.new_best = paid.is_best;
        if paid.is_server_record {
            let (guild_id, floors) = (player.guild_id(), self.climb.floors_cleared);
            settlement.record = NewRecord::of(&self.tower, guild_id, &self.run.user_id, floors);
        }
        for reward in &paid.milestones {
            let reason = format!("Tour : palier {}", reward.floor);
            prizes::pay(player, reward, &reason).await;
        }
        settlement.milestones = Milestone::named(db, paid.milestones).await;
        Ok(settlement)
    }

    /// The shards kept once the end took its share. Nothing leaves the tower of the clans.
    fn kept(&self, ending: Ending) -> f64 {
        if self.mode() == Mode::Clan {
            return 0.0;
        }
        let rules = self.tower.rules();
        let outcome = match ending {
            Ending::Dead => Outcome::Dead {
                kept: rules.death_shard_percent,
            },
            Ending::Left => Outcome::Left {
                kept: rules.leave_shard_percent,
                is_safe: self.climb.safe_leave,
            },
        };
        kept_shards(self.climb.shards, outcome)
    }

    fn killer(&self, ending: Ending) -> Option<String> {
        let foe = self.climb.encounter.as_ref();
        foe.filter(|_| ending == Ending::Dead)
            .map(|foe| foe.name.clone())
    }

    /// `false` when it was closed already.
    async fn close(
        &self,
        transaction: &DatabaseTransaction,
        ending: Ending,
        kept: f64,
    ) -> Result<bool, DbErr> {
        let climb = &self.climb;
        let mut closed = run::ActiveModel {
            status: Set(ending.name().to_string()),
            ended_at: Set(Some(now())),
            shards_earned: Set(kept as i32),
            floors_cleared: Set(climb.floors_cleared),
            rooms_explored: Set(rooms_explored(climb)),
            killed_by: Set(self.killer(ending)),
            floor_keys: Set(Some(climb.floor_keys.clone().unwrap_or_default())),
            ..<run::ActiveModel as Default>::default()
        };
        let place = climb.map.as_ref();
        if ending == Ending::Dead
            && self.mode() != Mode::Clan
            && let Some(place) = place
        {
            closed.death_room = Set(Some(place.pos.clone()));
            closed.death_floor_key = Set(Some(place.layout.print()));
            if let Some(piece) = best_piece(&climb.gear) {
                closed.ghost_gear = Set(Some(serde_json::to_value(piece).map_err(unreadable)?));
            }
        }
        let closed = run::Entity::update_many()
            .set(closed)
            .filter(run::Column::Id.eq(self.run.id.as_str()))
            .filter(run::Column::Status.eq(ACTIVE))
            .exec(transaction)
            .await?;
        Ok(closed.rows_affected > 0)
    }

    /// Pays the climber, held meanwhile. The climb of the day has its own ranking: it
    /// touches neither the season, nor the records, nor the milestones.
    async fn pay(&self, transaction: &DatabaseTransaction, kept: f64) -> Result<Paid, DbErr> {
        let id = self.run.profile_id.as_str();
        let climber = climber::Entity::find_by_id(id)
            .lock_exclusive()
            .one(transaction)
            .await?
            .ok_or_else(|| DbErr::RecordNotFound(format!("rpg_tower_profiles {id}")))?;
        let (floors, rooms) = (self.climb.floors_cleared, rooms_explored(&self.climb));
        let is_daily = self.mode() == Mode::Daily;
        let at = now();
        let week = week_start(at);
        let this_week = if climber.week_start == Some(week) {
            climber.week_shards
        } else {
            0
        };
        let streak_bonus = if is_daily {
            rounded(kept * streak_bonus(climber.daily_streak))
        } else {
            0.0
        };
        let cap = self.tower.rules().weekly_shard_cap;
        let granted = under_weekly_cap(kept + streak_bonus, this_week.into(), cap);
        // Begun before the season, it counts neither for its ranking nor for its milestones.
        let is_in_season = !is_daily && self.run.started_at >= self.tower.season_started_at();
        let is_higher = floors > climber.best_floor
            || (floors == climber.best_floor && floors > 0 && rooms > climber.best_rooms);
        let is_best = is_in_season && is_higher;
        let is_server_record = is_best && floors > self.best_of_others(transaction).await?;
        let milestones = if is_in_season {
            self.milestones(transaction, &climber).await?
        } else {
            Vec::new()
        };

        let of_milestones: i32 = milestones.iter().map(|reward| reward.shards).sum();
        let gain = (granted as i32).saturating_add(of_milestones);
        let mut row = climber::ActiveModel {
            id: Unchanged(climber.id),
            shards: Set(climber.shards.saturating_add(gain)),
            lifetime_shards: Set(climber.lifetime_shards.saturating_add(gain)),
            week_shards: Set(this_week.saturating_add(granted as i32)),
            week_start: Set(Some(week)),
            ..<climber::ActiveModel as Default>::default()
        };
        if is_best {
            row.best_floor = Set(floors);
            row.best_rooms = Set(rooms);
            row.best_floor_at = Set(Some(at));
        }
        if !is_daily && floors > climber.best_floor_all_time {
            row.best_floor_all_time = Set(floors);
        }
        if !milestones.is_empty() {
            let mut claimed = climber.claimed_reward_ids.unwrap_or_default();
            claimed.extend(milestones.iter().map(|reward| reward.id.clone()));
            row.claimed_reward_ids = Set(Some(claimed));
        }
        row.update(transaction).await?;
        Ok(Paid {
            granted,
            streak_bonus,
            is_best,
            is_server_record,
            milestones,
        })
    }

    async fn best_of_others(&self, transaction: &DatabaseTransaction) -> Result<i32, DbErr> {
        let best: Option<i32> = search!(climber::Entity =>
            GuildId eq self.run.guild_id.as_str(), Id ne self.run.profile_id.as_str(),
            desc BestFloor)
        .into_select()
        .select_only()
        .column(climber::Column::BestFloor)
        .into_tuple()
        .one(transaction)
        .await?;
        Ok(best.unwrap_or(0))
    }

    /// Those just reached, and never paid.
    async fn milestones(
        &self,
        transaction: &DatabaseTransaction,
        climber: &climber::Model,
    ) -> Result<Vec<reward::Model>, DbErr> {
        let reached = search!(reward::Entity =>
            GuildId eq self.run.guild_id.as_str(), Kind eq "MILESTONE", Enabled eq true,
            Floor lte self.climb.floors_cleared, asc Floor)
        .into_select()
        .all(transaction)
        .await?;
        let claimed = climber.claimed_reward_ids.as_deref().unwrap_or_default();
        let is_new = |reward: &reward::Model| !claimed.contains(&reward.id);
        Ok(reached.into_iter().filter(is_new).collect())
    }

    /// What there is to tell before anything is paid.
    fn summary(&self, ending: Ending, is_expired: bool) -> Settlement {
        let climb = &self.climb;
        let is_clan = self.mode() == Mode::Clan;
        let worn = climb.gear.worn().filter(|_| !is_clan);
        Settlement {
            floors_cleared: climb.floors_cleared,
            kills: climb.kills,
            expired: is_expired,
            rooms_explored: rooms_explored(climb),
            killed_by: self.killer(ending),
            gear: worn.map(|piece| piece.name.clone()).collect(),
            daily: self.mode() == Mode::Daily,
            clan: is_clan,
            ..Settlement::of(ending)
        }
    }

    /// Settled meanwhile by someone else: how it ended for them.
    async fn read_again(&self, db: &ADb, settlement: &mut Settlement) -> Result<(), DbErr> {
        let done = run::Entity::find_by_id(self.run.id.as_str())
            .one(db)
            .await?;
        if let Some(done) = done {
            settlement.outcome = Ending::of(&done.status).unwrap_or(settlement.outcome);
            settlement.shards = done.shards_earned.into();
        }
        Ok(())
    }
}
