//! `/api/dashboard/guilds/{guild_id}/calls/config`: who may plan a call of the
//! staff, everyone or some roles and members only.
use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use crate::{record_write, refused};
use base_bot::told::live_updates;
use base_database::db::create_or_change;
use base_discord::server_content::server;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::IsoDate;
use entities_team::{
    call_permission_config as config,
    call_permission_config::{CallPermissionMode, Column, Entity},
};
use guild_core::access::InGuild;

const EVERYONE: &str = "EVERYONE";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CallRightsAnswer<'a> {
    config: ShownCallRights<'a>,
    /// Said to who reads the rule, not to who writes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    can_create: Option<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownCallRights<'a> {
    guild_id: &'a str,
    mode: &'a str,
    allowed_role_ids: &'a [String],
    allowed_user_ids: &'a [String],
    /// Left out where no rule was ever written.
    #[serde(skip_serializing_if = "Option::is_none")]
    created_at: Option<IsoDate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    updated_at: Option<IsoDate>,
}

impl<'a> ShownCallRights<'a> {
    fn usual(guild_id: &'a str) -> Self {
        Self {
            guild_id,
            mode: EVERYONE,
            allowed_role_ids: &[],
            allowed_user_ids: &[],
            created_at: None,
            updated_at: None,
        }
    }
}

impl<'a> From<&'a config::Model> for ShownCallRights<'a> {
    fn from(config: &'a config::Model) -> Self {
        Self {
            guild_id: &config.guild_id,
            mode: config.mode.db_value(),
            allowed_role_ids: config.allowed_role_ids.as_deref().unwrap_or_default(),
            allowed_user_ids: config.allowed_user_ids.as_deref().unwrap_or_default(),
            created_at: Some(IsoDate(config.created_at)),
            updated_at: Some(IsoDate(config.updated_at)),
        }
    }
}

/// `GET /calls/config`: the rule, and whether who asks may plan a call. Each
/// server has its own, even inside a network: it names Discord roles.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let guild_id = member.guild_id.as_str();
    let config = search!(Entity => GuildId eq guild_id)
        .first(&engine.db)
        .await?;

    let can_create = may_plan(&member, config.as_ref()).await?;
    let config = config
        .as_ref()
        .map_or_else(|| ShownCallRights::usual(guild_id), ShownCallRights::from);
    let answer = CallRightsAnswer {
        config,
        can_create: Some(can_create),
    };
    Ok(Json(answer).into_response())
}

/// Whether the member may plan a call, under the rule `config` of the server.
async fn may_plan(member: &InGuild, config: Option<&config::Model>) -> Result<bool, Failure> {
    let Some(config) = config else {
        return Ok(true);
    };
    let user_id = member.session.user_id.as_str();
    if member.access.can_manage_settings()
        || config.mode.db_value() == EVERYONE
        || lists(&config.allowed_user_ids, user_id)
    {
        return Ok(true);
    }
    let me = server::member(&member.guild_id, user_id).await?;
    Ok((*me).as_ref().is_some_and(|me| {
        me.role_ids()
            .any(|role| lists(&config.allowed_role_ids, role))
    }))
}

/// Refuses who may not plan a call.
pub(super) async fn enter_to_plan(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let config = search!(Entity => GuildId eq member.guild_id.as_str())
        .first(db)
        .await?;
    if may_plan(member, config.as_ref()).await? {
        Ok(())
    } else {
        Err(refused(StatusCode::FORBIDDEN, "api.call_plan_refused"))
    }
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
    record_write(&engine, &member, "Mise à jour permissions appels", &details).await;
    // The calls belong to the planning of the staff.
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    let answer = CallRightsAnswer {
        config: (&saved).into(),
        can_create: None,
    };
    Ok(Json(answer).into_response())
}

fn lists(list: &Option<Vec<String>>, id: &str) -> bool {
    list.iter().flatten().any(|listed| listed == id)
}
