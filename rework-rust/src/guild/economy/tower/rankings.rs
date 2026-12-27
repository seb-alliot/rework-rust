//! Who climbed the highest, this season and today.
use runique::{prelude::*, utils::aliases::ADb};

use entities_games::{rpg_tower_profile as climber, rpg_tower_run as run};

const RANKED: u64 = 10;

/// A climber: their best floor, its rooms and its date, and their climbs.
pub(super) type Climber = (String, i32, i32, Option<NaiveDateTime>, i32);

/// The ten who climbed the highest this season.
pub(super) async fn ranking(db: &ADb, data_id: &str) -> Result<Vec<Climber>, DbErr> {
    climber::Entity::find()
        .select_only()
        .columns([
            climber::Column::UserId,
            climber::Column::BestFloor,
            climber::Column::BestRooms,
            climber::Column::BestFloorAt,
            climber::Column::TotalRuns,
        ])
        .filter(climber::Column::GuildId.eq(data_id))
        .filter(climber::Column::BestFloor.gt(0))
        .order_by_desc(climber::Column::BestFloor)
        .order_by_desc(climber::Column::BestRooms)
        .order_by_asc(climber::Column::BestFloorAt)
        .limit(RANKED)
        .into_tuple()
        .all(db)
        .await
}

/// The climbs of the day, which are the same for everybody: one by player.
pub(super) type Climb = (String, i32, i32, String, Option<NaiveDateTime>);

/// The ten who climbed the highest today.
pub(super) async fn daily_ranking(db: &ADb, data_id: &str, day: &str) -> Result<Vec<Climb>, DbErr> {
    run::Entity::find()
        .select_only()
        .columns([
            run::Column::UserId,
            run::Column::FloorsCleared,
            run::Column::RoomsExplored,
            run::Column::Status,
            run::Column::EndedAt,
        ])
        .filter(run::Column::GuildId.eq(data_id))
        .filter(run::Column::Mode.eq("DAILY"))
        .filter(run::Column::DailyKey.eq(day))
        .filter(run::Column::Status.ne("ACTIVE"))
        .order_by_desc(run::Column::FloorsCleared)
        .order_by_desc(run::Column::RoomsExplored)
        .order_by_asc(run::Column::EndedAt)
        .limit(RANKED)
        .into_tuple()
        .all(db)
        .await
}

/// How many climbs there are of each status.
pub(super) async fn runs_by_status(db: &ADb, data_id: &str) -> Result<Vec<(String, i64)>, DbErr> {
    run::Entity::find()
        .select_only()
        .column(run::Column::Status)
        .column_as(run::Column::Id.count(), "runs")
        .filter(run::Column::GuildId.eq(data_id))
        .group_by(run::Column::Status)
        .into_tuple()
        .all(db)
        .await
}
