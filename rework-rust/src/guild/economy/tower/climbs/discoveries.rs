//! The trapped rooms a player met: their guide only tells of those.
use runique::prelude::*;
use sea_query::{ExprTrait, Func, extension::postgres::PgBinOper};

use base_database::db::now;
use entities_games::rpg_tower_profile::{Column, Entity};
use guild_progression::players::Playing;
use guild_rpg::tower::engine::{notices::Notice, state::ClimbState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HiddenRoom {
    Mimic,
    Ambush,
    Wanderer,
}

impl HiddenRoom {
    pub const ALL: [Self; 3] = [Self::Mimic, Self::Ambush, Self::Wanderer];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Mimic => "MIMIC",
            Self::Ambush => "AMBUSH",
            Self::Wanderer => "WANDERER",
        }
    }
}

/// Those the last action made the player fall into.
pub(super) fn met(before: &ClimbState, after: &ClimbState) -> Vec<HiddenRoom> {
    let faces_mimic = |climb: &ClimbState| {
        let foe = climb.encounter.as_ref();
        foe.is_some_and(|foe| foe.is_mimic)
    };
    let mut met = Vec::new();
    if faces_mimic(after) && !faces_mimic(before) {
        met.push(HiddenRoom::Mimic);
    }
    match after.notice {
        Some(Notice::Ambush { .. }) => met.push(HiddenRoom::Ambush),
        Some(Notice::Wanderer { .. }) => met.push(HiddenRoom::Wanderer),
        _ => {}
    }
    met
}

/// Writes them down, and gives those that were still unknown. The action is played: a
/// failure is only logged.
pub(super) async fn record(db: &ADb, climber_id: &str, met: Vec<HiddenRoom>) -> Vec<HiddenRoom> {
    let mut fresh = Vec::new();
    for room in met {
        match write(db, climber_id, room).await {
            Ok(true) => fresh.push(room),
            Ok(false) => {}
            Err(error) => {
                tracing::warn!(%error, climber_id, "découverte de salle non enregistrée");
            }
        }
    }
    fresh
}

/// `false` when it was known already.
async fn write(db: &ADb, climber_id: &str, room: HiddenRoom) -> Result<bool, DbErr> {
    let known = || {
        let none = Expr::value(Vec::<String>::new());
        Expr::expr(Func::coalesce([Expr::col(Column::DiscoveredRooms), none]))
    };
    let one = vec![room.name().to_string()];
    let more = Func::cust("array_append").args([known(), Expr::val(room.name())]);
    let written = Entity::update_many()
        .col_expr(Column::DiscoveredRooms, Expr::expr(more))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.eq(climber_id))
        .filter(known().binary(PgBinOper::Contains, Expr::value(one)).not())
        .exec(db)
        .await?;
    Ok(written.rows_affected > 0)
}

pub(super) async fn known(player: &impl Playing) -> Result<Vec<HiddenRoom>, DbErr> {
    let (data_id, user_id) = (player.data_id(), player.user_id());
    let known: Option<Option<Vec<String>>> =
        search!(Entity => GuildId eq data_id, UserId eq user_id)
            .into_select()
            .select_only()
            .column(Column::DiscoveredRooms)
            .into_tuple()
            .one(player.db())
            .await?;
    let known = known.flatten().unwrap_or_default();
    let rooms = known.iter().filter_map(|name| {
        let mut all = HiddenRoom::ALL.into_iter();
        all.find(|room| room.name() == name)
    });
    Ok(rooms.collect())
}
