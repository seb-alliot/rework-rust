//! `/api/dashboard/guilds/{guild_id}/api-keys`: the keys a member of the
//! staff made to reach the server from outside.
//! Only its SHA-256 is kept: the key itself is given once, when it is made.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::tf};
use sea_orm::TransactionTrait;

use super::{line_named, refused, written};
use crate::{
    common::{
        crypto::{hex, random_bytes, sha256_hex},
        db::now,
        format::iso_date,
        request::JsonBody,
        response::Failure,
    },
    entities::api_key,
    guild::{access::InGuild, network::data_server},
};

/// What a key may be allowed to do.
const PERMISSIONS: [&str; 2] = ["recruitment:forms", "recruitment:manage"];
const USUAL_NAME: &str = "Mon clé API";

/// `GET /api-keys`: the member's own keys still in use, none for someone who
/// isn't in the staff.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let user_id = member.session.user_id.as_str();
    let staff_id = line_named(db, &data_id, user_id).await?;
    let Some(staff_id) = staff_id else {
        return Ok(Json(json!({ "keys": [] })).into_response());
    };
    // The keys stay with the server they were made on, even inside a network.
    let keys = api_key::Entity::find()
        .filter(api_key::Column::GuildId.eq(member.guild_id.as_str()))
        .filter(api_key::Column::IsActive.eq(true))
        .filter(api_key::Column::CreatedByUserId.eq(staff_id))
        .all(db)
        .await?;
    let keys: Vec<Value> = keys.iter().map(shown).collect();
    Ok(Json(json!({ "keys": keys })).into_response())
}

/// A key without its hash: only the ends the member recognises it by.
fn shown(key: &api_key::Model) -> Value {
    json!({
        "id": key.id,
        "displayKey": key.display_key,
        "name": key.name,
        "permissions": key.permissions.as_deref().unwrap_or_default(),
        "isActive": key.is_active,
        "lastUsedAt": key.last_used_at.as_ref().map(iso_date),
        "createdAt": iso_date(&key.created_at),
    })
}

/// The permissions sent, each once; `None` when one of them is unknown.
fn permissions_in(sent: Option<&Value>) -> Option<Vec<String>> {
    let mut kept: Vec<String> = Vec::new();
    for sent in sent.and_then(Value::as_array).into_iter().flatten() {
        let permission = sent.as_str().filter(|sent| PERMISSIONS.contains(sent))?;
        if !kept.iter().any(|kept| kept == permission) {
            kept.push(permission.to_string());
        }
    }
    Some(kept)
}

/// `POST /api-keys`: `{ name?, permissions? }`. The new key replaces the ones
/// the member had.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    // A key acts in the name of who made it: only the staff makes one.
    let staff_id = line_named(db, &data_id, &member.session.user_id)
        .await?
        .ok_or_else(|| refused(StatusCode::FORBIDDEN, "api.absence_not_in_staff"))?;
    let permissions = permissions_in(sent.get("permissions")).ok_or_else(|| {
        let why = tf("api.api_key_permission_unknown", &[&PERMISSIONS.join(", ")]);
        Failure::refused(StatusCode::BAD_REQUEST, &why)
    })?;
    let name = sent.get("name").and_then(Value::as_str);
    let name = name.filter(|name| !name.is_empty()).unwrap_or(USUAL_NAME);
    let secret = random_bytes::<32>().ok_or_else(|| {
        refused(
            StatusCode::INTERNAL_SERVER_ERROR,
            "api.recruitment_key_unavailable",
        )
    })?;
    let secret = format!("kb_{}", hex(&secret));
    let display_key = format!("{}...{}", &secret[..8], &secret[secret.len() - 4..]);

    let transaction = db.begin().await?;
    api_key::Entity::update_many()
        .set(api_key::ActiveModel {
            is_active: Set(false),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(api_key::Column::GuildId.eq(member.guild_id.as_str()))
        .filter(api_key::Column::CreatedByUserId.eq(staff_id.as_str()))
        .filter(api_key::Column::IsActive.eq(true))
        .exec(&transaction)
        .await?;
    let key = api_key::ActiveModel {
        guild_id: Set(member.guild_id.clone()),
        created_by_user_id: Set(staff_id),
        key_hash: Set(sha256_hex(&secret)),
        display_key: Set(display_key),
        name: Set(name.to_string()),
        permissions: Set(Some(permissions)),
        is_active: Set(true),
        ..Default::default()
    };
    let key = key.insert(&transaction).await?;
    transaction.commit().await?;

    let details = format!("Clé API créée: {}", key.display_key);
    written(&engine, &member, "Création clé API", &details).await;
    let made = json!({
        "id": key.id,
        "fullKey": secret,
        "displayKey": key.display_key,
        "name": key.name,
        "permissions": key.permissions.unwrap_or_default(),
    });
    Ok((StatusCode::CREATED, Json(made)).into_response())
}

#[derive(Deserialize)]
pub struct KeyInPath {
    key_id: String,
}

/// `DELETE /api-keys/{key_id}`: revokes one of the member's own keys, or any of
/// the server for an administrator, who has to be in the staff too.
pub async fn revoke(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(KeyInPath { key_id }): Path<KeyInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let Some(key) = api_key::Entity::find_by_id(key_id.as_str())
        .filter(api_key::Column::GuildId.eq(member.guild_id.as_str()))
        .one(db)
        .await?
    else {
        return Err(refused(StatusCode::NOT_FOUND, "api.api_key_not_found"));
    };
    let data_id = data_server(db, &member.guild_id).await;
    let staff_id = line_named(db, &data_id, &member.session.user_id).await?;
    let is_allowed = staff_id
        .is_some_and(|id| id == key.created_by_user_id || member.access.can_manage_settings());
    if !is_allowed {
        return Err(refused(StatusCode::FORBIDDEN, "api.api_key_not_yours"));
    }
    let revoked = api_key::ActiveModel {
        id: Set(key.id),
        is_active: Set(false),
        ..Default::default()
    };
    revoked.update(db).await?;

    let details = format!("Clé API supprimée: {key_id}");
    written(&engine, &member, "Suppression clé API", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
