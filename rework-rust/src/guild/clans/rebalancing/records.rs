//! What the database says of the seasons, the points and the bets of the
//! members.
use runique::sea_orm::QueryTrait;
use runique::{prelude::*, utils::aliases::ADb};

use super::activity::Window;
use crate::{
    bets::{JOINED, OPEN},
    seasons::SeasonState,
};
use base_database::db::now;
use entities_community_life::{
    clan_contribution_event as event, clan_member_contribution as contribution,
};
use entities_games::{clan_bet as bet, clan_bet_participant as participant};

pub(super) async fn points_of(
    db: &ADb,
    data_id: &str,
    season: i32,
) -> Result<HashMap<String, i64>, DbErr> {
    let sums: Vec<(String, Option<i64>)> =
        search!(contribution::Entity => GuildId eq data_id, Season eq season)
            .into_select()
            .select_only()
            .column(contribution::Column::UserId)
            .column_as(contribution::Column::Xp.sum(), "points")
            .group_by(contribution::Column::UserId)
            .into_tuple()
            .all(db)
            .await?;
    let sums = sums.into_iter();
    Ok(sums
        .map(|(user_id, points)| (user_id, points.unwrap_or(0)))
        .collect())
}

async fn first_gain(db: &ADb, data_id: &str, season: i32) -> Result<Option<NaiveDateTime>, DbErr> {
    search!(event::Entity => GuildId eq data_id, Season eq season, asc CreatedAt)
        .into_select()
        .select_only()
        .column(event::Column::CreatedAt)
        .into_tuple()
        .one(db)
        .await
}

/// The season under way and the one before. No table keeps the dates of a
/// season that ended: its first gain tells when it opened.
pub(super) async fn seasons(
    db: &ADb,
    data_id: &str,
    state: &SeasonState,
) -> Result<(Window, Option<Window>), DbErr> {
    let season = state.current_clan_season;
    let now = now();
    let first = first_gain(db, data_id, season).await?;
    let start = [state.clan_season_starts_at, first]
        .into_iter()
        .flatten()
        .fold(now, Ord::min);
    let current = Window { start, end: now };
    if season <= 1 {
        return Ok((current, None));
    }
    let previous = first_gain(db, data_id, season - 1).await?;
    let previous = previous.filter(|opened| *opened < start);
    Ok((
        current,
        previous.map(|opened| Window {
            start: opened,
            end: start,
        }),
    ))
}

/// Those with a stake in a bet still open: it keeps them in their clan, where the
/// points will come back.
pub async fn in_open_bets(db: &ADb, data_id: &str) -> Result<HashSet<String>, DbErr> {
    let open = bet::Entity::find()
        .select_only()
        .column(bet::Column::Id)
        .filter(bet::Column::GuildId.eq(data_id))
        .filter(bet::Column::Status.is_in(OPEN))
        .into_query();
    let rows: Vec<(String, String)> = search!(participant::Entity => Status eq JOINED)
        .filter(participant::Column::BetId.in_subquery(open))
        .into_select()
        .select_only()
        .columns([participant::Column::UserId, participant::Column::UserKey])
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .flat_map(|(user_id, key)| [user_id, key])
        .collect())
}
