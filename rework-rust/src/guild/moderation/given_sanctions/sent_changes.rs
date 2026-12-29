//! The changes to the sanctions already given, as the dashboard's API sends them.
// Bot: modules/sanctions.ts.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{
    sanction_changes::{
        Change, change_many, check_change, check_moderation, check_removal, delete_one, restore,
    },
    sanction_import,
};
use base_web::{request::JsonBody, response::Failure};
use guild_core::access::{InGuild, Own};

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

/// Refuses who doesn't moderate, in the words of the route.
async fn moderating(engine: &AEngine, member: &InGuild, why: &str) -> Result<(), Failure> {
    if !member.access.can_moderate() {
        return Err(refused(StatusCode::FORBIDDEN, why));
    }
    check_moderation(&engine.db, member).await
}

/// `POST /sanctions/bulk`: `{ action, sanctionIds, reason }`.
pub async fn send_bulk(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    moderating(&engine, &member, "api.sanctions_change_refused").await?;
    let change = sent["action"].as_str().and_then(Change::named);
    let change =
        change.ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.sanctions_action_invalid"))?;
    check_change(&engine.db, &member, change).await?;
    let ids = sent["sanctionIds"].as_array().into_iter().flatten();
    let ids: Vec<&str> = ids
        .filter_map(Value::as_str)
        .filter(|id| !id.is_empty())
        .collect();
    let count = change_many(&engine, &member, change, &ids, sent["reason"].as_str()).await?;
    Ok(Json(json!({ "ok": true, "count": count })).into_response())
}

/// `DELETE /sanctions/{sanction_id}`
pub async fn send_removal(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, sanction_id)): Path<(String, String)>,
) -> Result<Response, Failure> {
    check_removal(&engine.db, &member).await?;
    delete_one(&engine, &member, &sanction_id).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `POST /sanctions/deleted/{deletion_id}/restore`
pub async fn send_restoration(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, deletion_id)): Path<(String, String)>,
) -> Result<Response, Failure> {
    check_removal(&engine.db, &member).await?;
    let sanction_id = restore(&engine, &member, &deletion_id).await?;
    Ok(Json(json!({ "ok": true, "sanctionId": sanction_id })).into_response())
}

/// `POST /sanctions/import`: `{ source, rows }`.
pub async fn send_import(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    moderating(&engine, &member, "api.sanction_import_forbidden").await?;
    let source = sent["source"].as_str().unwrap_or_default();
    let imported = sanction_import::add(&engine, &member, &sent["rows"], source).await?;
    let errors = imported.refused.iter();
    let errors: Vec<Value> = errors
        .map(|(index, why)| json!({ "index": index, "error": why }))
        .collect();
    let answer = json!({
        "ok": true,
        "imported": imported.added,
        "skippedDuplicates": imported.already_there,
        "errors": errors,
    });
    Ok(Json(answer).into_response())
}
