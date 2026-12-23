//! `/wellbeing/cases/{case_id}/reporter-reply` and `/extend`: answering who
//! reported a case, and keeping a closed one another year.
use runique::prelude::serde_json::json;
use runique::prelude::*;
use sea_orm::TransactionTrait;

use super::{
    CLOSED, Cell,
    case_record::{add_events, locked, touch, whole},
    refused, sealed,
};
use crate::{
    common::{
        request::JsonBody,
        response::Failure,
        sent_values::{cut, text},
    },
    entities::{wellbeing_case as case, wellbeing_reporter_message as message},
    guild::access::Own,
};

const LONGEST_REPLY: usize = 500;

#[derive(Deserialize)]
pub struct CaseInPath {
    case_id: String,
}

fn wrong(why: &str) -> Failure {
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
    let case = locked(&transaction, &cell, &case_id).await?;
    if case.tracking_code_hash.is_none_or(|hash| hash.is_empty()) {
        return Err(wrong("api.wellbeing_case_no_code"));
    }
    let reply = cut(text(sent.get("message")), LONGEST_REPLY);
    if reply.is_empty() {
        return Err(wrong("api.wellbeing_message_required"));
    }
    let reply = message::ActiveModel {
        case_id: Set(case_id.clone()),
        from_reporter: Set(false),
        content: Set(sealed(reply, cell.guild_id())?),
        author_id: Set(Some(cell.user_id().to_owned())),
        ..Default::default()
    };
    reply.insert(&transaction).await?;
    touch(&transaction, &case_id).await?;
    let done = [("REPORTER_REPLY", Some("SET"))];
    add_events(&transaction, &cell, &case_id, &done).await?;
    transaction.commit().await?;
    Ok(Json(json!({ "item": whole(db, &case_id).await? })).into_response())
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
        return Err(wrong("api.wellbeing_case_not_closed"));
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
    Ok(Json(json!({ "item": whole(db, &case_id).await? })).into_response())
}
