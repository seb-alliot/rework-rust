//! How many assaults a member may still lead in a raid.
use runique::prelude::*;

use crate::raids::raid::teams_of;
use entities_games::{
    rpg_raid::Model as Raid, rpg_raid_assault as assault, rpg_raid_bonus as bonus,
    rpg_raid_team as team,
};

#[derive(Clone, Copy, Debug)]
pub struct Allowance {
    pub done: i32,
    /// The assaults bought included.
    pub most: i32,
    pub has_bought: bool,
}

impl Allowance {
    pub fn left(self) -> i32 {
        Ord::max(0, self.most - self.done)
    }
}

pub trait UnderWay {
    /// Counted on the whole raid and not on a team: who changes guild would get new
    /// assaults each time.
    fn allowance(
        &self,
        db: &impl ConnectionTrait,
        user_id: &str,
    ) -> impl Future<Output = Result<Allowance, DbErr>> + Send;

    /// Its teams, the closest to the end first.
    fn teams(&self, db: &ADb) -> impl Future<Output = Result<Vec<team::Model>, DbErr>> + Send;
}

impl UnderWay for Raid {
    async fn allowance(
        &self,
        db: &impl ConnectionTrait,
        user_id: &str,
    ) -> Result<Allowance, DbErr> {
        let done = assault::Entity::find()
            .filter(assault::Column::UserId.eq(user_id))
            .filter(assault::Column::RaidTeamId.in_subquery(teams_of(&self.id)))
            .count(db)
            .await?;
        let bought: Option<i32> =
            search!(bonus::Entity => RaidId eq self.id.as_str(), UserId eq user_id)
                .into_select()
                .select_only()
                .column(bonus::Column::ExtraAssaults)
                .into_tuple()
                .one(db)
                .await?;
        let bought = bought.unwrap_or(0);
        Ok(Allowance {
            done: i32::try_from(done).unwrap_or(i32::MAX),
            most: self.assaults_per_member.saturating_add(bought),
            has_bought: bought > 0,
        })
    }

    async fn teams(&self, db: &ADb) -> Result<Vec<team::Model>, DbErr> {
        search!(team::Entity =>
            RaidId eq self.id.as_str(), asc RemainingHealth, asc TeamName)
        .all(db)
        .await
    }
}
