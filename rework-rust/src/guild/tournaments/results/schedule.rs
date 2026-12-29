//! `PUT …/schedule/{phase}/{stage}/{round}/{position}`: when and where a match is played,
//! even before its players are known. Without either, it has none.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use runique::sea_orm::TransactionTrait;

use super::{
    MatchInPath,
    held::{STARTED, enter, hold},
    loading::load,
    no_match, not_running,
};
use crate::on_discord::changed;
use base_database::db::create_or_change;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{cut_text, date_in, text};
use entities_community_life::tournament_match_slot::{ActiveModel, Column, Entity};
use guild_core::access::Own;

const LONGEST_PLACE: usize = 80;

/// `{ startsAt?, place? }`
pub async fn set(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<MatchInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let spot = path.spot()?;
    let starts_at = sent.get("startsAt").and_then(Value::as_str);
    let starts_at = starts_at.and_then(date_in);
    let place = cut_text(text(sent.get("place")), LONGEST_PLACE);
    let id = path.tournament_id.as_str();

    let transaction = db.begin().await?;
    let tournament = hold(&transaction, &data_id, id, &STARTED).await?;
    let tournament = tournament.ok_or_else(not_running)?;
    let loaded = load(&transaction, &[&tournament]).await?.remove(id);
    let is_there = loaded.is_some_and(|loaded| {
        let board = &loaded.board;
        let found = board.find(spot.phase, spot.stage, spot.round, spot.position);
        found.is_some()
    });
    if !is_there {
        return Err(no_match());
    }
    if starts_at.is_none() && place.is_empty() {
        Entity::delete_many()
            .filter(Column::TournamentId.eq(id))
            .filter(Column::Phase.eq(spot.phase))
            .filter(Column::Stage.eq(spot.stage))
            .filter(Column::Round.eq(spot.round))
            .filter(Column::Position.eq(spot.position))
            .exec(&transaction)
            .await?;
    } else {
        let row = ActiveModel {
            tournament_id: Set(id.to_string()),
            guild_id: Set(tournament.guild_id.clone()),
            phase: Set(spot.phase),
            stage: Set(spot.stage.to_string()),
            round: Set(spot.round),
            position: Set(spot.position),
            starts_at: Set(starts_at),
            place: Set(place.to_string()),
            ..Default::default()
        };
        let key = [
            Column::TournamentId,
            Column::Phase,
            Column::Stage,
            Column::Round,
            Column::Position,
        ];
        create_or_change(&transaction, row, &key).await?;
    }
    transaction.commit().await?;
    changed(&engine, &member.guild_id, &tournament).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
