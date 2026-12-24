//! `/api/dashboard/guilds/{guild_id}/mcp-keys`: the keys an AI assistant
//! connects to the server with. A key acts with the permissions it was given,
//! in the name of who made it: the bot refuses it once that member loses their
//! rights on the server. Only its SHA-256 is kept.
//!
//! The bot runs the MCP server: it keeps the connection logs (`/mcp-logs`).
use runique::prelude::serde_json::{Value, json};
use runique::{axum::http::HeaderMap, prelude::*, translation::t, utils::aliases::ADb};

use super::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    mcp::discovery::public_base,
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        crypto::{hex, random_bytes, sha256_hex},
        db::now,
        format::iso_date,
        json_web_token,
        request::JsonBody,
        response::Failure,
    },
    entities::mcp_api_key::{self as key, McpKeyPermission},
    settings::SETTINGS,
};

/// The section of the management center that opens the keys.
const MCP: &str = "mcp_integrations";
/// What a key reads when nothing is chosen.
const USUAL_PERMISSIONS: [&str; 3] = ["READ_STATS", "READ_MEMBERS", "READ_SANCTIONS"];

/// Who signs a direct link and who it is for: the bot checks both.
const DIRECT_LINK: &str = "kotbo-mcp-direct";
/// Thirty days.
const DIRECT_LINK_SECONDS: i64 = 30 * 24 * 60 * 60;

/// What the member is about to do.
#[derive(Clone, Copy)]
enum Doing {
    Reading,
    Writing,
    Removing,
}

/// Lets in the administrators, and the roles the management center gave the
/// keys to: seeing the section isn't enough to read them.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
    let rights = Sections::of(db, member, MCP).await?.rights(MCP);
    if member.access.can_manage_settings() {
        return Ok(());
    }
    match doing {
        Doing::Reading if !rights.can_view => Err(sections::closed(MCP)),
        Doing::Reading if !rights.can_configure => {
            let why = t("api.mcp_keys_closed");
            Err(Failure::refused(StatusCode::FORBIDDEN, &why))
        }
        Doing::Writing if !rights.can_configure => Err(sections::admins_only()),
        Doing::Removing if !rights.can_delete => Err(sections::admins_only()),
        _ => Ok(()),
    }
}

/// Lets in who may make a key: the page asks before it reads what was sent.
pub async fn may_make(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, Doing::Writing).await
}

/// `GET /mcp-keys`: the keys in service, the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let keys = key::Entity::find()
        .filter(key::Column::GuildId.eq(member.guild_id.as_str()))
        .filter(key::Column::IsActive.eq(true))
        .order_by_desc(key::Column::CreatedAt)
        .all(db)
        .await?;
    let keys: Vec<Value> = keys
        .iter()
        .map(|key| {
            json!({
                "id": key.id,
                "name": key.name,
                "displayKey": key.display_key,
                "permissions": permissions_of(key),
                "isActive": key.is_active,
                "lastUsedAt": key.last_used_at.as_ref().map(iso_date),
                "createdAt": iso_date(&key.created_at),
                "ownerId": key.owner_id,
            })
        })
        .collect();
    Ok(Json(keys).into_response())
}

/// `POST /mcp-keys`: the key itself is given once, here.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let name = body.get("name").and_then(Value::as_str).map(str::trim);
    let Some(name) = name.filter(|name| !name.is_empty()) else {
        return Err(refused(StatusCode::BAD_REQUEST, "api.mcp_key_name_missing"));
    };
    let permissions = permissions_in(body.get("permissions"))
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.mcp_key_permissions_invalid"))?;
    let secret = random_bytes::<32>()
        .map(|bytes| format!("mcp_{}", hex(&bytes)))
        .ok_or_else(|| refused(StatusCode::INTERNAL_SERVER_ERROR, "api.mcp_key_unavailable"))?;

    let created = key::ActiveModel {
        guild_id: Set(member.guild_id.clone()),
        name: Set(name.to_string()),
        key_hash: Set(sha256_hex(&secret)),
        display_key: Set(format!(
            "{}...{}",
            &secret[..8],
            &secret[secret.len() - 4..]
        )),
        permissions: Set(Some(permissions)),
        // The key acts in the name of who makes it: that is what lets the bot
        // cut it when this account loses its rights on the server.
        owner_id: Set(Some(member.session.user_id.clone())),
        ..Default::default()
    }
    .insert(db)
    .await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    let answer = json!({
        "id": created.id,
        "name": created.name,
        "displayKey": created.display_key,
        "permissions": permissions_of(&created),
        "isActive": created.is_active,
        "createdAt": iso_date(&created.created_at),
        "fullKey": secret,
    });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

#[derive(Deserialize)]
pub struct KeyInPath {
    key_id: String,
}

/// `DELETE /mcp-keys/{key_id}`: the key stops working; it is kept, turned off.
pub async fn turn_off(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(KeyInPath { key_id }): Path<KeyInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Removing).await?;
    key::Entity::update_many()
        .set(key::ActiveModel {
            is_active: Set(false),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(key::Column::Id.eq(key_id))
        .filter(key::Column::GuildId.eq(member.guild_id.as_str()))
        .exec(db)
        .await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `GET /mcp-keys/{key_id}/direct-url`: an address that signs in with the key
/// by itself, for the assistants that can't send one.
pub async fn read_direct_link(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(KeyInPath { key_id }): Path<KeyInPath>,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    enter(db, &member, Doing::Reading).await?;
    let found: Option<String> = key::Entity::find_by_id(key_id)
        .select_only()
        .column(key::Column::Id)
        .filter(key::Column::GuildId.eq(guild_id))
        .filter(key::Column::IsActive.eq(true))
        .into_tuple()
        .one(db)
        .await?;
    let Some(key_id) = found else {
        return Err(refused(StatusCode::NOT_FOUND, "api.mcp_key_not_found"));
    };
    let Some(secret) = SETTINGS.mcp_signing_secret.as_deref() else {
        tracing::warn!("lien MCP direct impossible : aucun secret de signature");
        let why = "api.mcp_direct_link_failed";
        return Err(refused(StatusCode::INTERNAL_SERVER_ERROR, why));
    };

    let now = Utc::now();
    let end = now + chrono::Duration::seconds(DIRECT_LINK_SECONDS);
    let claims = json!({
        "guildId": guild_id,
        "typ": "mcp_direct",
        "scope": "mcp",
        "iat": now.timestamp(),
        "exp": end.timestamp(),
        "aud": DIRECT_LINK,
        "iss": DIRECT_LINK,
        "sub": key_id,
    });
    let token = json_web_token::sign(secret, &claims);
    let base = public_base(&headers);
    Ok(Json(json!({
        "directUrl": format!("{base}/api/mcp-direct/{guild_id}/{token}"),
        "expiresAt": iso_date(&end.naive_utc()),
    }))
    .into_response())
}

/// The permissions asked for, without those that don't exist; the usual ones
/// when none is sent. `None` for what isn't a list.
fn permissions_in(sent: Option<&Value>) -> Option<Vec<McpKeyPermission>> {
    let known = |name: &str| name.parse::<McpKeyPermission>().ok();
    match sent {
        None | Some(Value::Null) => Some(USUAL_PERMISSIONS.into_iter().filter_map(known).collect()),
        Some(Value::Array(sent)) => Some(
            sent.iter()
                .filter_map(Value::as_str)
                .filter_map(known)
                .collect(),
        ),
        Some(_) => None,
    }
}

fn permissions_of(key: &key::Model) -> Vec<&'static str> {
    key.permissions
        .iter()
        .flatten()
        .map(McpKeyPermission::db_value)
        .collect()
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}
