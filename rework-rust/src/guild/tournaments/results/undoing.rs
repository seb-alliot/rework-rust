//! `POST …/history/{change_id}/undo`: the last entry is taken back, and the result before
//! it returns.
use runique::prelude::{serde_json::json, *};
use runique::sea_orm::TransactionTrait;

use super::{
    Spot,
    entering::{SPOT, result_row},
    held::{STARTED, enter, hold},
    not_running, refused, settle,
};
use crate::drafts::note;
use base_database::db::{create_or_change, now};
use base_web::response::Failure;
use entities_community_life::{
    tournament_result as result,
    tournament_result_change::{ActiveModel, Column, Entity},
};
use guild_core::access::Own;

#[derive(Deserialize)]
pub struct ChangeInPath {
    tournament_id: String,
    change_id: String,
}

/// Refuses an entry that isn't the last one: another was made since the page was read.
pub async fn undo(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<ChangeInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let staff_id = member.session.user_id.as_str();
    let id = path.tournament_id.as_str();
    let transaction = db.begin().await?;
    let tournament = hold(&transaction, &data_id, id, &STARTED).await?;
    let tournament = tournament.ok_or_else(not_running)?;
    let last = Entity::find()
        .filter(Column::TournamentId.eq(id))
        .filter(Column::UndoneAt.is_null())
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .one(&transaction)
        .await?;
    let last = last
        .filter(|last| last.id == path.change_id)
        .ok_or_else(|| refused(StatusCode::CONFLICT, "tournament_undo_stale"))?;

    let spot = Spot {
        phase: last.phase,
        stage: &last.stage,
        round: last.round,
        position: last.position,
    };
    let scores = last.previous_scores.as_deref().unwrap_or_default();
    if scores.is_empty() {
        result::Entity::delete_many()
            .filter(result::Column::TournamentId.eq(id))
            .filter(result::Column::Phase.eq(spot.phase))
            .filter(result::Column::Stage.eq(spot.stage))
            .filter(result::Column::Round.eq(spot.round))
            .filter(result::Column::Position.eq(spot.position))
            .exec(&transaction)
            .await?;
    } else {
        let entrant_ids = last.previous_entrant_ids.as_deref().unwrap_or_default();
        let row = result_row(&tournament, &spot, entrant_ids, scores, staff_id);
        create_or_change(&transaction, row, &SPOT).await?;
    }
    Entity::update_many()
        .set(ActiveModel {
            undone_at: Set(Some(now())),
            undone_by: Set(Some(staff_id.to_string())),
            ..Default::default()
        })
        .filter(Column::Id.eq(&last.id))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    settle(&engine, &member.guild_id, &data_id, id).await?;
    note(&engine, &member, "Annulation d'une saisie", &last.id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
