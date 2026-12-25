//! `/wellbeing/cases/{case_id}/reporter-reply` and `/extend`: answering who
//! reported a case, and keeping a closed one another year.
use runique::prelude::serde_json::json;
use runique::{http::request::Request as Page, prelude::*, utils::aliases::ADb};
use sea_orm::{DatabaseTransaction, TransactionTrait};

use super::case_record::{add_events, complete_case, locked, mark_case_active};
use crate::{CLOSED, Cell, formulaires::ReporterReply, refused, sealed};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_support::{wellbeing_case as case, wellbeing_reporter_message as message};
use form_shared::sent_columns::checked;
use guild_core::access::{InGuild, Own};

#[derive(Deserialize)]
pub struct CaseInPath {
    case_id: String,
}

fn bad_request(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
}

/// `POST /wellbeing/cases/{case_id}/reporter-reply`: `{ message }`. They read it
/// with their code: the cell never knows who they are.
pub async fn reply(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;

    let transaction = db.begin().await?;
    check_code(&transaction, &cell, &case_id).await?;
    let reply = ReporterReply::content_in(text(sent.get("message")));
    if reply.is_empty() {
        return Err(bad_request(ReporterReply::NEEDS_CONTENT));
    }
    send(db, transaction, &cell, case_id, reply).await
}

/// The same from the form of the page.
pub async fn reply_sent(
    engine: &AEngine,
    member: &InGuild,
    case_id: String,
    sent: ReporterReply,
    request: &Page,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member.clone()).await?;

    let transaction = db.begin().await?;
    check_code(&transaction, &cell, &case_id).await?;
    let form = checked(sent, request).await?;
    send(db, transaction, &cell, case_id, form.content()).await
}

/// Locks the case, and refuses one whose author has no code to read an answer with.
async fn check_code(
    transaction: &DatabaseTransaction,
    cell: &Cell,
    case_id: &str,
) -> Result<(), Failure> {
    let case = locked(transaction, cell, case_id).await?;
    if case.tracking_code_hash.is_none_or(|hash| hash.is_empty()) {
        return Err(bad_request("api.wellbeing_case_no_code"));
    }
    Ok(())
}

async fn send(
    db: &ADb,
    transaction: DatabaseTransaction,
    cell: &Cell,
    case_id: String,
    reply: &str,
) -> Result<Response, Failure> {
    let reply = message::ActiveModel {
        case_id: Set(case_id.clone()),
        from_reporter: Set(false),
        content: Set(sealed(reply, cell.guild_id())?),
        author_id: Set(Some(cell.user_id().to_owned())),
        ..Default::default()
    };
    reply.insert(&transaction).await?;
    mark_case_active(&transaction, &case_id).await?;
    let done = [("REPORTER_REPLY", Some("SET"))];
    add_events(&transaction, cell, &case_id, &done).await?;
    transaction.commit().await?;
    Ok(Json(json!({ "item": complete_case(db, &case_id).await? })).into_response())
}

/// `POST /wellbeing/cases/{case_id}/extend`: the date of a closed case starts
/// again from its last change.
pub async fn extend(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;

    let transaction = db.begin().await?;
    if locked(&transaction, &cell, &case_id).await?.status != CLOSED {
        return Err(bad_request("api.wellbeing_case_not_closed"));
    }
    let extended = case::ActiveModel {
        id: Set(case_id.clone()),
        purge_warned_at: Set(None),
        ..Default::default()
    };
    extended.update(&transaction).await?;
    add_events(&transaction, &cell, &case_id, &[("EXTENDED", None)]).await?;
    transaction.commit().await?;

    let details = format!("Dossier {case_id} prolongé d'un an.");
    let action = "Conservation Cellule de suivi";
    cell.noted(&engine, "Manuel", action, &details).await;
    Ok(Json(json!({ "item": complete_case(db, &case_id).await? })).into_response())
}
