//! `DELETE /wellbeing/cases/{case_id}`, and `/restore`: a case doesn't disappear in a
//! click. It goes to the bin, which the bot empties of those left there for 30 days.
use runique::prelude::serde_json::json;
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use super::{
    CaseInPath,
    case_record::{add_events, locked, locked_whole},
    whole_case::case_answer,
};
use crate::{Cell, Place};
use base_database::db::now;
use base_web::response::Failure;
use entities_support::wellbeing_case as case;
use guild_core::access::Own;

const DAYS_IN_BIN: i64 = 30;

/// `DELETE /wellbeing/cases/{case_id}`.
pub async fn throw_away(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;

    let transaction = db.begin().await?;
    locked(&transaction, &cell, &case_id).await?;
    let thrown = case::ActiveModel {
        id: Set(case_id.clone()),
        deleted_at: Set(Some(now())),
        deleted_by_id: Set(Some(cell.user_id().to_owned())),
        deleted_by_name: Set(Some(cell.user_name().to_owned())),
        ..Default::default()
    };
    thrown.update(&transaction).await?;
    add_events(&transaction, &cell, &case_id, &[("TRASHED", None)]).await?;
    transaction.commit().await?;

    let details = format!("Dossier {case_id} mis à la corbeille (purge dans {DAYS_IN_BIN} jours).");
    let action = "Suppression Cellule de suivi";
    cell.noted(&engine, "Manuel", action, &details).await;
    cell.tell_case_change(db, "mis à la corbeille", Vec::new());
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `POST /wellbeing/cases/{case_id}/restore`.
pub async fn restore(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;

    let transaction = db.begin().await?;
    locked_whole(&transaction, &cell, &case_id, Place::Bin).await?;
    let restored = case::ActiveModel {
        id: Set(case_id.clone()),
        deleted_at: Set(None),
        deleted_by_id: Set(None),
        deleted_by_name: Set(None),
        last_activity_at: Set(now()),
        ..Default::default()
    };
    restored.update(&transaction).await?;
    add_events(&transaction, &cell, &case_id, &[("RESTORED", None)]).await?;
    transaction.commit().await?;

    let details = format!("Dossier {case_id} restauré depuis la corbeille.");
    let action = "Restauration Cellule de suivi";
    cell.noted(&engine, "Manuel", action, &details).await;
    cell.tell_case_change(db, "restauré", Vec::new());
    case_answer(db, &case_id, StatusCode::OK, None).await
}
