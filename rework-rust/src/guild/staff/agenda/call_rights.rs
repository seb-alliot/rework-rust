//! `/api/dashboard/guilds/{guild_id}/calls/config`: who may plan a call of the
//! staff, everyone or some roles and members only.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use base::{
    bot::told::live_updates,
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::create_or_change,
        web::{request::JsonBody, response::Failure},
        writing::format::iso_date,
    },
    discord::server_content::server,
};
use entities_team::{
    call_permission_config as config,
    call_permission_config::{CallPermissionMode, Column, Entity},
};
use guild_core::{access::InGuild, journal};

const EVERYONE: &str = "EVERYONE";

/// `GET /calls/config`: the rule, and whether who asks may plan a call. Each
/// server has its own, even inside a network: it names Discord roles.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let guild_id = member.guild_id.as_str();
    let user_id = member.session.user_id.as_str();
    let config = Entity::find_by_id(guild_id).one(&engine.db).await?;

    let can_create = match config.as_ref() {
        _ if member.access.can_manage_settings() => true,
        None => true,
        Some(config) if config.mode.db_value() == EVERYONE => true,
        Some(config) => {
            lists(&config.allowed_user_ids, user_id) || {
                let me = server::member(guild_id, user_id).await?;
                (*me).as_ref().is_some_and(|me| {
                    me.role_ids()
                        .any(|role| lists(&config.allowed_role_ids, role))
                })
            }
        }
    };
    let config = config.as_ref().map_or_else(
        || {
            json!({
                "guildId": guild_id,
                "mode": EVERYONE,
                "allowedRoleIds": [],
                "allowedUserIds": [],
            })
        },
        call_rights_as_json,
    );
    Ok(Json(json!({ "config": config, "canCreate": can_create })).into_response())
}

/// `POST /calls/config`: `{ mode, allowedRoleIds, allowedUserIds }`; a list
/// left out is emptied.
pub async fn save_call_rights(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sent = body.get("mode").and_then(Value::as_str);
    let Some(mode) = sent.and_then(|mode| mode.parse::<CallPermissionMode>().ok()) else {
        let why = t("api.call_rights_mode_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let listed = |name: &str| -> Vec<String> {
        let sent = body.get(name).and_then(Value::as_array);
        sent.into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect()
    };

    let changes = config::ActiveModel {
        guild_id: Set(member.guild_id.clone()),
        mode: Set(mode),
        allowed_role_ids: Set(Some(listed("allowedRoleIds"))),
        allowed_user_ids: Set(Some(listed("allowedUserIds"))),
        ..Default::default()
    };
    let saved = create_or_change(db, changes, &[Column::GuildId]).await?;

    let count = |list: &Option<Vec<String>>| list.as_ref().map_or(0, Vec::len);
    let details = format!(
        "Mode: {}, Rôles: {}, Membres: {}",
        saved.mode.db_value(),
        count(&saved.allowed_role_ids),
        count(&saved.allowed_user_ids),
    );
    let entry = journal::Entry {
        module: "Staff Management",
        action: "Mise à jour permissions appels",
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    // The calls belong to the planning of the staff.
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok(Json(json!({ "config": call_rights_as_json(&saved) })).into_response())
}

fn call_rights_as_json(config: &config::Model) -> Value {
    json!({
        "guildId": config.guild_id,
        "mode": config.mode.db_value(),
        "allowedRoleIds": config.allowed_role_ids.as_deref().unwrap_or_default(),
        "allowedUserIds": config.allowed_user_ids.as_deref().unwrap_or_default(),
        "createdAt": iso_date(&config.created_at),
        "updatedAt": iso_date(&config.updated_at),
    })
}

fn lists(list: &Option<Vec<String>>, id: &str) -> bool {
    list.iter().flatten().any(|listed| listed == id)
}
