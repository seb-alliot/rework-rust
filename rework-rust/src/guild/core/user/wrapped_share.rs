//! `DELETE /api/user/wrapped/guilds/{guild_id}/me/share` and
//! `GET /api/public/wrapped/share/{token}`: the public link to a member's
//! Wrapped, taken back by the member and read by whoever holds it.
//!
//! Sharing stays with the bot: it computes a Wrapped never opened yet.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};
use sea_orm::Condition;
use sea_query::Expr;

use super::wrapped::{YEAR, is_published};
use crate::{features, network::data_server};
use base::{
    auth::signed_in::SignedIn,
    common::{
        database::db::now,
        web::{
            limits::rate_limiter,
            request::{GuildInPath, VisitorIp},
            response::{Failure, json_error},
        },
        writing::format::iso_date,
    },
};
use entities_servers::guild;
use entities_wrapped_recaps::{
    wrapped_guild_setting as setting,
    wrapped_snapshot::{Column, Entity},
};

const MEMBER: &str = "member";
/// The module whose slides leave a Wrapped once it is turned off.
const ECONOMY: &str = "economy";
const ECONOMY_SLIDES: [&str; 1] = ["rpg"];
/// The slides that name other members, who shared nothing.
const ABOUT_OTHERS: [&str; 2] = ["accomplices", "staff"];
const NO_STORE: [(&str, &str); 1] = [("cache-control", "no-store")];
const KEPT_A_MINUTE: [(&str, &str); 1] = [("cache-control", "public, max-age=60")];

/// Changes a member may make, per minute.
static CHANGES: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(20, 60));
/// Shared Wrappeds an address may read, per minute.
static PUBLIC_READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(60, 60));

#[derive(Deserialize)]
pub struct TokenInPath {
    token: String,
}

fn too_many() -> Response {
    json_error(
        StatusCode::TOO_MANY_REQUESTS,
        &t("api.too_many_requests_moment"),
    )
}

/// `DELETE …/me/share`: the link dies at once. Nothing to do for a member
/// whose Wrapped was never computed.
pub async fn revoke(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(path): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let user_id = session.user_id.as_str();
    if !CHANGES.is_allowed(user_id) {
        return Ok(too_many());
    }
    let Some(guild_id) = path.guild_id.as_deref() else {
        let why = t("api.server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let own = || {
        Condition::all()
            .add(Column::GuildId.eq(data_id.as_str()))
            .add(Column::UserId.eq(user_id))
            .add(Column::Year.eq(YEAR))
            .add(Column::Kind.eq(MEMBER))
    };
    let shared_at: Option<Option<NaiveDateTime>> = Entity::find()
        .select_only()
        .column(Column::SharedAt)
        .filter(own())
        .into_tuple()
        .one(db)
        .await?;
    let Some(shared_at) = shared_at else {
        let none = json!({ "shared": false, "token": null, "sharedAt": null });
        return Ok(Json(json!({ "share": none })).into_response());
    };

    Entity::update_many()
        .col_expr(Column::ShareToken, Expr::value(Option::<String>::None))
        .col_expr(Column::RevokedAt, Expr::value(Some(now())))
        .filter(own())
        .exec(db)
        .await?;
    let share = json!({
        "shared": false,
        "token": null,
        "sharedAt": shared_at.as_ref().map(iso_date),
    });
    Ok(Json(json!({ "share": share })).into_response())
}

/// A token as the bot draws them: 20 to 64 letters, digits, `_` or `-`.
fn is_token(token: &str) -> bool {
    (20..=64).contains(&token.len())
        && token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

/// `GET /api/public/wrapped/share/{token}`: the member's Wrapped without
/// their Discord identifier nor the slides about other members. A link taken
/// back, or of a server closed again, answers as one that never existed.
pub async fn read_shared(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(TokenInPath { token }): Path<TokenInPath>,
) -> Result<Response, Failure> {
    if !PUBLIC_READS.is_allowed(&visitor.key()) {
        return Ok(too_many());
    }
    let gone = || {
        let why = json_error(StatusCode::NOT_FOUND, &t("api.wrapped_not_shared"));
        (NO_STORE, why).into_response()
    };
    if !is_token(&token) {
        return Ok(gone());
    }
    let db = &engine.db;
    let Some(shared) = Entity::find()
        .filter(Column::ShareToken.eq(token))
        .one(db)
        .await?
    else {
        return Ok(gone());
    };
    if shared.kind != MEMBER || shared.shared_at.is_none() || shared.revoked_at.is_some() {
        return Ok(gone());
    }
    // The lock closes the links too.
    let lock_override: Option<Option<bool>> = setting::Entity::find_by_id(shared.guild_id.as_str())
        .select_only()
        .column(setting::Column::LockOverride)
        .into_tuple()
        .one(db)
        .await?;
    if !is_published(false, lock_override.flatten()) {
        return Ok(gone());
    }
    // The Wrapped may have been computed before the module was turned off.
    let server = guild::Entity::find_by_id(shared.guild_id.as_str())
        .one(db)
        .await?;
    let has_economy = match &server {
        Some(server) => {
            let (_, running) = features::of_server(db, server).await?;
            running.get(ECONOMY) != Some(&false)
        }
        None => true,
    };

    let mut snapshot = shared.data;
    let is_shown = |slide: &Value| {
        let id = slide.get("id").and_then(Value::as_str).unwrap_or_default();
        !ABOUT_OTHERS.contains(&id) && (has_economy || !ECONOMY_SLIDES.contains(&id))
    };
    if let Some(slides) = snapshot.get_mut("slides").and_then(Value::as_array_mut) {
        slides.retain(is_shown);
    }
    if let Some(told) = snapshot.as_object_mut() {
        let meta = told.entry("meta").or_insert_with(|| json!({}));
        if let Some(meta) = meta.as_object_mut() {
            meta.insert("frozen".to_string(), shared.frozen_at.is_some().into());
            let frozen_at = shared.frozen_at.as_ref().map(iso_date);
            meta.insert("frozenAt".to_string(), frozen_at.into());
            meta.insert("userId".to_string(), Value::Null);
        }
        let subject = told.entry("subject").or_insert_with(|| json!({}));
        if let Some(subject) = subject.as_object_mut() {
            subject.insert("userId".to_string(), "".into());
        }
    }
    let answer = Json(json!({ "snapshot": snapshot }));
    Ok((KEPT_A_MINUTE, answer).into_response())
}
