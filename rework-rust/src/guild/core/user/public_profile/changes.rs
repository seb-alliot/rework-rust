//! `PATCH /api/public/profile/{user_id}`: the bio of the member and whether
//! their profile is private. Theirs, not those of a server: they are written on
//! each of their profiles.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{MemberInPath, check_id, last_profile, opened::open_on_shared_servers};
use base_auth::{session::Session, signed_in::SignedIn};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use entities_servers::member_profile::{ActiveModel, Column, Entity};

/// As the browser counts.
const LONGEST_BIO: usize = 500;

pub async fn save(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    check_id(&user_id)?;
    if session.user_id != user_id {
        let why = t("api.public_profile_not_yours");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    save_own(&engine, &session, &sent).await
}

/// `sent`: `{ bio, isProfilePrivate }`. What it leaves out stays.
pub async fn save_own(
    engine: &AEngine,
    session: &Session,
    sent: &Value,
) -> Result<Response, Failure> {
    let invalid = || Failure::refused(StatusCode::BAD_REQUEST, &t("api.public_profile_invalid"));
    let bio = match sent.get("bio") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::String(bio)) if bio.encode_utf16().count() <= LONGEST_BIO => {
            Some(Some(bio.trim().to_string()))
        }
        Some(_) => return Err(invalid()),
    };
    let is_private = match sent.get("isProfilePrivate") {
        None => None,
        Some(Value::Bool(is_private)) => Some(*is_private),
        Some(_) => return Err(invalid()),
    };

    let db = &engine.db;
    let user_id = session.user_id.as_str();
    let mut kept = last_profile(db, user_id).await?;
    if kept.is_none() {
        // They never wrote anywhere: their profiles are opened, not refused.
        open_on_shared_servers(db, session).await?;
        kept = last_profile(db, user_id).await?;
    }
    let Some(kept) = kept else {
        let why = t("api.public_profile_missing");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let bio = bio.unwrap_or(kept.bio);
    let is_private = is_private.unwrap_or(kept.is_profile_private);
    // All of them: the one read is the last to change, soon another server's.
    Entity::update_many()
        .set(ActiveModel {
            bio: Set(bio.clone()),
            is_profile_private: Set(is_private),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    let saved = json!({ "bio": bio, "isProfilePrivate": is_private });
    Ok(Json(json!({ "ok": true, "profile": saved })).into_response())
}
