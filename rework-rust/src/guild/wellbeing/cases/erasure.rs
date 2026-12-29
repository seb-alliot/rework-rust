//! `POST /wellbeing/cases/{case_id}/purge-request` and `/purge`: a case of the bin erased
//! before its time. One person asks, another agrees.
use runique::chrono::TimeDelta;
use runique::prelude::serde_json::json;
use runique::prelude::*;
use runique::sea_orm::{ModelTrait, TransactionTrait};

use super::{
    CaseInPath,
    case_record::{add_events, locked_whole},
};
use crate::{Cell, Place, refused};
use base_database::db::now;
use base_web::response::Failure;
use entities_support::wellbeing_case as case;
use guild_core::access::Own;

/// How long someone else has to agree.
const REQUEST_HOURS: i64 = 72;

const ACTION: &str = "Suppression Cellule de suivi";

/// Whether the request made at `asked_at` still waits.
fn is_waiting(asked_at: NaiveDateTime) -> bool {
    now() - asked_at < TimeDelta::hours(REQUEST_HOURS)
}

/// `POST /wellbeing/cases/{case_id}/purge-request`.
pub async fn ask(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;

    let transaction = db.begin().await?;
    let case = locked_whole(&transaction, &cell, &case_id, Place::Bin).await?;
    // One under way isn't replaced: someone agrees, or its time runs out.
    if is_asked(&case) && case.purge_requested_at.is_some_and(is_waiting) {
        return Err(refused(
            StatusCode::CONFLICT,
            "api.wellbeing_purge_already_asked",
        ));
    }
    let asked = case::ActiveModel {
        id: Set(case_id.clone()),
        purge_requested_by_id: Set(Some(cell.user_id().to_owned())),
        purge_requested_by_name: Set(Some(cell.user_name().to_owned())),
        purge_requested_at: Set(Some(now())),
        ..Default::default()
    };
    asked.update(&transaction).await?;
    add_events(&transaction, &cell, &case_id, &[("PURGE_REQUESTED", None)]).await?;
    transaction.commit().await?;

    let details = format!(
        "Effacement définitif du dossier {case_id} demandé, à valider par une autre personne."
    );
    cell.noted(&engine, "Sécurité", ACTION, &details).await;
    cell.tell_case_change(db, "proposé à l'effacement définitif", Vec::new());
    Ok(Json(json!({ "ok": true })).into_response())
}

fn is_asked(case: &case::Model) -> bool {
    let asked_by = case.purge_requested_by_id.as_deref();
    asked_by.is_some_and(|id| !id.is_empty())
}

/// `POST /wellbeing/cases/{case_id}/purge`: everything the case holds goes with it.
// Bot: wellbeingRetentionPolicy.ts, `purgeApprovalError`.
pub async fn erase(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;

    let transaction = db.begin().await?;
    let case = locked_whole(&transaction, &cell, &case_id, Place::Bin).await?;
    let conflict = |why| refused(StatusCode::CONFLICT, why);
    let asked_at = case.purge_requested_at.filter(|_| is_asked(&case));
    let asked_at = asked_at.ok_or_else(|| conflict("api.wellbeing_purge_not_asked"))?;
    if case.purge_requested_by_id.as_deref() == Some(cell.user_id()) {
        return Err(refused(
            StatusCode::FORBIDDEN,
            "api.wellbeing_purge_by_another",
        ));
    }
    if !is_waiting(asked_at) {
        return Err(conflict("api.wellbeing_purge_expired"));
    }
    let asked_by = case.purge_requested_by_name.clone();
    let asked_by = asked_by.or_else(|| case.purge_requested_by_id.clone());
    case.delete(&transaction).await?;
    transaction.commit().await?;

    let details = format!(
        "Dossier {case_id} effacé définitivement (demande de {}).",
        asked_by.unwrap_or_default()
    );
    cell.noted(&engine, "Sécurité", ACTION, &details).await;
    cell.tell_case_change(db, "effacé définitivement", Vec::new());
    Ok(Json(json!({ "ok": true })).into_response())
}
