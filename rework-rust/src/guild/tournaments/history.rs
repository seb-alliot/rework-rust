//! `GET /tournaments/{tournament_id}/history`: who entered, corrected or
//! cleared which result.
use runique::prelude::*;
use sea_orm::DerivePartialModel;

use super::{
    TOURNAMENTS, TournamentInPath,
    board::{HEATS, Kind, POINTS},
};
use base_discord_people::{
    identities::once_each,
    present_members::{Known, known_members},
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_community_life::tournament_result_change::{Column, Entity};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

const LISTED: u64 = 100;
/// The names alone are shown.
const PICTURE: u16 = 64;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Change {
    id: String,
    match_number: i32,
    stage: String,
    entrant_ids: Option<Vec<String>>,
    scores: Option<Vec<i32>>,
    previous_scores: Option<Vec<i32>>,
    changed_by: Option<String>,
    created_at: NaiveDateTime,
    undone_at: Option<NaiveDateTime>,
}

#[derive(Serialize)]
struct HistoryAnswer<'a> {
    changes: Vec<ShownChange<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownChange<'a> {
    id: &'a str,
    match_number: i32,
    kind: Kind,
    entrant_ids: &'a [String],
    scores: &'a [i32],
    previous_scores: &'a [i32],
    changed_by: Option<&'a str>,
    created_at: String,
    undone: bool,
}

/// `GET /tournaments/{tournament_id}/history`, the last entry first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TournamentInPath { tournament_id }): Path<TournamentInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::to_see(db, &member, TOURNAMENTS).await?;
    let guild_id = member.guild_id.as_str();
    let changes = Entity::find()
        .filter(Column::TournamentId.eq(tournament_id))
        .filter(Column::GuildId.eq(data_server(db, guild_id).await))
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .limit(LISTED)
        .into_partial_model::<Change>()
        .all(db)
        .await?;
    let staff_ids = once_each(changes.iter().filter_map(|one| one.changed_by.as_deref()));
    let staff = known_members(db, guild_id, &staff_ids, PICTURE).await?;

    let changes = changes
        .iter()
        .map(|change| {
            // Nobody for a vote of the members, an empty name for who left.
            let changed_by = change.changed_by.as_deref().map(|user_id| {
                let who = staff.get(user_id);
                who.and_then(Known::shown_here).unwrap_or_default()
            });
            let is_lobby = [POINTS, HEATS].contains(&change.stage.as_str());
            ShownChange {
                id: &change.id,
                match_number: change.match_number,
                kind: if is_lobby { Kind::Heat } else { Kind::Duel },
                entrant_ids: change.entrant_ids.as_deref().unwrap_or_default(),
                scores: change.scores.as_deref().unwrap_or_default(),
                previous_scores: change.previous_scores.as_deref().unwrap_or_default(),
                changed_by,
                created_at: iso_date(&change.created_at),
                undone: change.undone_at.is_some(),
            }
        })
        .collect();
    Ok(Json(HistoryAnswer { changes }).into_response())
}
