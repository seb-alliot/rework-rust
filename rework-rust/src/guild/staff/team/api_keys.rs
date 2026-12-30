//! `/api/dashboard/guilds/{guild_id}/api-keys`: the keys a member of the
//! staff made to reach the server from outside.
//! Only its SHA-256 is kept: the key itself is given once, when it is made.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::TransactionTrait;
use runique::{http::request::Request as Page, prelude::*};

use crate::{
    formulaires::{NewApiKey, usual_name},
    line_named, record_write, refused,
};
use base_database::db::now;
use base_security::crypto::{hex, random_bytes, sha256_hex};
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::IsoDate;
use entities_team::{api_key, staff_member};
use form_shared::sent_columns::checked;
use guild_core::{access::InGuild, network::data_server_of};

#[derive(Serialize)]
pub struct KeysAnswer<'a> {
    pub keys: Vec<ShownKey<'a>>,
}

/// `GET /api-keys`: the member's own keys still in use, none for someone who
/// isn't in the staff.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;
    let user_id = member.session.user_id.as_str();
    let staff_id = line_named(db, &data_id, user_id).await?;
    let Some(staff_id) = staff_id else {
        return Ok(Json(json!({ "keys": [] })).into_response());
    };
    // The keys stay with the server they were made on, even inside a network.
    let keys = search!(
        api_key::Entity =>
        GuildId eq member.guild_id.as_str(),
        IsActive eq true,
        CreatedByUserId eq staff_id
    )
    .all(db)
    .await?;
    let keys: Vec<_> = keys.iter().map(key_as_json).collect();
    Ok(Json(KeysAnswer { keys }).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownKey<'a> {
    pub id: &'a str,
    pub display_key: &'a str,
    pub name: &'a str,
    pub permissions: &'a [String],
    pub is_active: bool,
    pub last_used_at: Option<IsoDate>,
    pub created_at: IsoDate,
}

/// A key without its hash: only the ends the member recognises it by.
fn key_as_json(key: &api_key::Model) -> ShownKey<'_> {
    ShownKey {
        id: &key.id,
        display_key: &key.display_key,
        name: &key.name,
        permissions: key.permissions.as_deref().unwrap_or_default(),
        is_active: key.is_active,
        last_used_at: key.last_used_at.map(IsoDate),
        created_at: IsoDate(key.created_at),
    }
}

/// The permissions sent. What isn't a text stays, as no permission is called so.
fn permissions_in(sent: Option<&Value>) -> Vec<String> {
    let sent = sent.and_then(Value::as_array).into_iter().flatten();
    sent.map(|sent| {
        sent.as_str()
            .map_or_else(|| sent.to_string(), str::to_string)
    })
    .collect()
}

/// `POST /api-keys`: `{ name?, permissions? }`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let name = sent.get("name").and_then(Value::as_str);
    let name = name.filter(|name| !name.is_empty());
    let name = name.map_or_else(usual_name, str::to_string);
    let permissions = permissions_in(sent.get("permissions"));
    make(&engine, &member, name, permissions).await
}

/// The same from the form of the page.
pub async fn add_sent(
    engine: &AEngine,
    member: &InGuild,
    sent: NewApiKey,
    request: &Page,
) -> Result<Response, Failure> {
    let form = checked(sent, request).await?;
    make(engine, member, form.key_name(), form.permissions()).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedKey<'a> {
    pub id: &'a str,
    pub full_key: String,
    pub display_key: &'a str,
    pub name: &'a str,
    pub permissions: Vec<String>,
}

/// Makes the key `name`. It replaces the ones the member had.
async fn make(
    engine: &AEngine,
    member: &InGuild,
    name: String,
    permissions: Vec<String>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;
    // A key acts in the name of who made it: only the staff makes one.
    let staff_id = line_named(db, &data_id, &member.session.user_id)
        .await?
        .ok_or_else(|| refused(StatusCode::FORBIDDEN, "api.absence_not_in_staff"))?;
    let permissions = NewApiKey::permissions_in(permissions)
        .map_err(|why| Failure::refused(StatusCode::BAD_REQUEST, &why))?;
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
        name: Set(name),
        permissions: Set(Some(permissions)),
        is_active: Set(true),
        ..Default::default()
    };
    let key = key.insert(&transaction).await?;
    transaction.commit().await?;

    let details = format!("Clé API créée: {}", key.display_key);
    record_write(engine, member, "Création clé API", &details).await;
    let made = CreatedKey {
        id: &key.id,
        full_key: secret,
        display_key: &key.display_key,
        name: &key.name,
        permissions: key.permissions.unwrap_or_default(),
    };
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
    let Some(made_by) = search!(api_key::Entity =>
        Id eq key_id.as_str(), GuildId eq member.guild_id.as_str())
    .into_select()
    .select_only()
    .column(api_key::Column::CreatedByUserId)
    .into_tuple::<String>()
    .one(db)
    .await?
    else {
        return Err(refused(StatusCode::NOT_FOUND, "api.api_key_not_found"));
    };
    let data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;
    let staff_id = line_named(db, &data_id, &member.session.user_id).await?;
    let is_allowed =
        staff_id.is_some_and(|id| id == made_by || member.access.can_manage_settings());
    if !is_allowed {
        return Err(refused(StatusCode::FORBIDDEN, "api.api_key_not_yours"));
    }
    let revoked = api_key::ActiveModel {
        id: Set(key_id.clone()),
        is_active: Set(false),
        ..Default::default()
    };
    revoked.update(db).await?;

    let details = format!("Clé API supprimée: {key_id}");
    record_write(&engine, &member, "Suppression clé API", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
