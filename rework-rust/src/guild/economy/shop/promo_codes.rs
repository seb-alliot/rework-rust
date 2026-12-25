//! `/api/shop-admin/{guild_id}/codes`: the promo codes of the shop, a
//! discount in percent or a fixed amount on all offers or on some.
use runique::prelude::serde_json::json;
use runique::prelude::*;
use sea_orm::SqlErr;

use super::{MOST_CODES, enter, refused};
use crate::formulaires::PromoCode;
use base::common::web::{request::JsonBody, response::Failure};
use entities_games::shop_promo_code::{Column, Entity};
use guild_core::access::Own;

#[derive(Deserialize)]
pub struct CodeInPath {
    code_id: String,
}

/// `POST /codes`
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let mut code = PromoCode::read(&body, None).map_err(bad_request)?;
    let codes = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .count(db)
        .await?;
    if codes >= MOST_CODES {
        return Err(refused(StatusCode::CONFLICT, "too_many_codes"));
    }
    code.guild_id = Set(data_id);
    let saved = code.insert(db).await.map_err(code_taken)?;
    Ok((StatusCode::CREATED, Json(json!({ "id": saved.id }))).into_response())
}

/// `PATCH /codes/{code_id}`: what isn't sent stays as it was.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CodeInPath { code_id }): Path<CodeInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let existing = Entity::find_by_id(code_id.as_str())
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await?;
    let Some(existing) = existing else {
        return Err(refused(StatusCode::NOT_FOUND, "invalid_code"));
    };
    let mut code = PromoCode::read(&body, Some(&existing)).map_err(bad_request)?;
    code.id = Set(existing.id);
    code.update(db).await.map_err(code_taken)?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `DELETE /codes/{code_id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CodeInPath { code_id }): Path<CodeInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    Entity::delete_many()
        .filter(Column::Id.eq(code_id))
        .filter(Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

fn bad_request(code: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, code)
}

/// Two codes of a server can't read the same.
fn code_taken(error: DbErr) -> Failure {
    match error.sql_err() {
        Some(SqlErr::UniqueConstraintViolation(_)) => refused(StatusCode::CONFLICT, "code_taken"),
        _ => error.into(),
    }
}
