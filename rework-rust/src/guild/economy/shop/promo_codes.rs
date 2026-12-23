//! `/api/shop-admin/{guild_id}/codes`: the promo codes of the shop, a
//! discount in percent or a fixed amount on all offers or on some.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::SqlErr;

use super::{MOST_CODES, MOST_OFFERS, enter, refused};
use crate::{
    common::{
        request::JsonBody,
        response::Failure,
        sent_values::{date, number},
    },
    entities::shop_promo_code::{ActiveModel, Column, Entity, Model},
    guild::access::Own,
};

const MOST_PERCENT: f64 = 100.0;
/// The highest price of an offer, hence the highest amount taken off.
const HIGHEST_AMOUNT: f64 = 100_000_000.0;
const LONGEST_CODE: usize = 32;

#[derive(Deserialize)]
pub struct CodeInPath {
    code_id: String,
}

/// A code as members type it: upper case, a letter or digit first, then
/// letters, digits, `_` or `-`, 2 to 32 in all.
fn code_in(sent: &Value) -> Option<String> {
    let code = sent.as_str()?.trim().to_uppercase();
    let is_plain = |byte: u8| byte.is_ascii_uppercase() || byte.is_ascii_digit();
    let mut bytes = code.bytes();
    let is_code = (2..=LONGEST_CODE).contains(&code.len())
        && bytes.next().is_some_and(is_plain)
        && bytes.all(|byte| is_plain(byte) || byte == b'_' || byte == b'-');
    is_code.then_some(code)
}

/// The identifier of an offer, as the bot writes them.
fn is_offer_id(id: &str) -> bool {
    (20..=32).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// Whether JavaScript takes the value for false: nothing to read in it.
fn is_empty(sent: &Value) -> bool {
    match sent {
        Value::Null => true,
        Value::Bool(value) => !value,
        Value::Number(number) => number.as_f64() == Some(0.0),
        Value::String(text) => text.is_empty(),
        Value::Array(_) | Value::Object(_) => false,
    }
}

/// `POST /codes`
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let mut code = written(&body, None)?;
    let codes = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .count(db)
        .await?;
    if codes >= MOST_CODES {
        return Err(refused(StatusCode::CONFLICT, "too_many_codes"));
    }
    code.guild_id = Set(data_id);
    let saved = code.insert(db).await.map_err(taken)?;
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
    let mut code = written(&body, Some(&existing))?;
    code.id = Set(existing.id);
    code.update(db).await.map_err(taken)?;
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

/// Two codes of a server can't read the same.
fn taken(error: DbErr) -> Failure {
    match error.sql_err() {
        Some(SqlErr::UniqueConstraintViolation(_)) => refused(StatusCode::CONFLICT, "code_taken"),
        _ => error.into(),
    }
}

/// The code the body describes, over `existing` for a change. Refuses a
/// code of the wrong form and one that takes nothing off.
fn written(body: &Value, existing: Option<&Model>) -> Result<ActiveModel, Failure> {
    let code = match body.get("code") {
        Some(sent) => code_in(sent),
        None => existing.map(|existing| existing.code.clone()),
    };
    let Some(code) = code else {
        return Err(refused(StatusCode::BAD_REQUEST, "invalid_code"));
    };

    // A percentage wins over an amount: a code is one or the other.
    let taken_off = |name: &str, kept: Option<i32>, most: f64| match body.get(name) {
        Some(sent) => number(Some(sent))
            .filter(|number| *number > 0.0)
            .map(|number| number.floor().min(most) as i32)
            .filter(|number| *number > 0),
        None => kept
            .filter(|kept| *kept > 0)
            .map(|kept| kept.min(most as i32)),
    };
    let percent_off = taken_off(
        "percentOff",
        existing.and_then(|existing| existing.percent_off),
        MOST_PERCENT,
    );
    let amount_off = if percent_off.is_some() {
        None
    } else {
        taken_off(
            "amountOff",
            existing.and_then(|existing| existing.amount_off),
            HIGHEST_AMOUNT,
        )
    };
    if percent_off.is_none() && amount_off.is_none() {
        return Err(refused(StatusCode::BAD_REQUEST, "invalid_discount"));
    }

    let max_uses = match body.get("maxUses") {
        Some(Value::Null) => None,
        Some(Value::String(text)) if text.is_empty() => None,
        // Anything that isn't a number of at least 1 counts for a single use.
        Some(sent) => Some(
            number(Some(sent))
                .map(f64::floor)
                .filter(|uses| *uses >= 1.0)
                .map_or(1, |uses| uses.min(f64::from(i32::MAX)) as i32),
        ),
        None => existing.and_then(|existing| existing.max_uses),
    };
    let expires_at = match body.get("expiresAt") {
        Some(sent) if is_empty(sent) => None,
        Some(sent) => date(sent),
        None => existing.and_then(|existing| existing.expires_at),
    };
    let offer_ids = match body.get("offerIds").and_then(Value::as_array) {
        Some(sent) => {
            let mut ids: Vec<String> = Vec::new();
            for id in sent.iter().filter_map(Value::as_str) {
                if is_offer_id(id) && !ids.iter().any(|kept| kept == id) {
                    ids.push(id.to_string());
                }
            }
            ids.truncate(MOST_OFFERS);
            ids
        }
        None => existing
            .and_then(|existing| existing.offer_ids.clone())
            .unwrap_or_default(),
    };
    let enabled = body
        .get("enabled")
        .and_then(Value::as_bool)
        .or(existing.map(|existing| existing.enabled))
        .unwrap_or(true);

    Ok(ActiveModel {
        code: Set(code),
        percent_off: Set(percent_off),
        amount_off: Set(amount_off),
        max_uses: Set(max_uses),
        expires_at: Set(expires_at),
        offer_ids: Set(Some(offer_ids)),
        enabled: Set(enabled),
        ..Default::default()
    })
}
