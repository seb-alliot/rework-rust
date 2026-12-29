//! `POST /wellbeing/cases/{case_id}/send-resources`: the help the cell knows of, sent in
//! private to the person the case is about.
use runique::prelude::serde_json::json;
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use super::{
    CaseInPath,
    case_record::{add_events, locked, mark_case_active, not_found},
};
use crate::{Cell, alerts, refused, setup::help};
use base_discord::requests::messages::{self, Message};
use base_web::response::Failure;
use entities_support::wellbeing_case as case;
use guild_core::access::Own;

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;
    let bad_request = |why| refused(StatusCode::BAD_REQUEST, why);

    let subject = case::Entity::find_by_id(case_id.as_str())
        .filter(cell.visible_cases())
        .select_only()
        .column(case::Column::SubjectUserId)
        .into_tuple::<Option<String>>()
        .one(db)
        .await?
        .ok_or_else(not_found)?
        .filter(|id| !id.is_empty())
        .ok_or_else(|| bad_request("api.wellbeing_case_no_member"))?;
    let resources = help::resources_of(cell.config.as_ref());
    if resources.is_empty() {
        return Err(bad_request("api.wellbeing_no_resources"));
    }

    let server = alerts::server_name(cell.guild_id()).await;
    let message = Message::text(help::in_words(&server, &resources));
    let sent_from = alerts::sent_from(db, cell.guild_id()).await;
    if let Err(refusal) = messages::tell(&subject, message, &sent_from).await {
        tracing::warn!(%refusal, "ressources d'aide non remises");
        return Err(refused(
            StatusCode::CONFLICT,
            "api.wellbeing_message_refused",
        ));
    }

    let count = resources.len().to_string();
    let transaction = db.begin().await?;
    locked(&transaction, &cell, &case_id).await?;
    let done = [("RESOURCES_SENT", Some(count.as_str()))];
    add_events(&transaction, &cell, &case_id, &done).await?;
    mark_case_active(&transaction, &case_id).await?;
    transaction.commit().await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
