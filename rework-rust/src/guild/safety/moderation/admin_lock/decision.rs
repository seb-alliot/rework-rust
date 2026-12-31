//! `POST /admin-lock/{request_id}/decide`: approves or refuses an administrator
//! permission the lock held back, does it on Discord, then writes the message of the
//! staff again.
// Bot: adminLockService.ts, `decideAdminLockRequest`.
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{Lang, current_lang},
};

use super::{
    RequestInPath, enter, find_request, private_copies, request_as_json,
    request_message::{refresh, written},
};
use crate::{applied_sanctions::Person, bot_texts::said};
use base_bot::told::after_write::{ADMIN_LOCK, tell_bot_about};
use base_database::db::{now, read_column};
use base_discord::{
    members::roles,
    rights::permissions::parse,
    server_content::{
        role_changes::{self, RoleSettings},
        server::{self, Server},
    },
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_kotbo_admin::admin_permission_request::{
    ActiveModel, AdminPermissionRequestStatus as Status, AdminPermissionRequestType as Kind,
    Column, Entity, Model,
};
use entities_protection::auto_mod_config;
use guild_core::{
    access::{InGuild, Own},
    language,
};

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(RequestInPath { request_id }): Path<RequestInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let (decision, reason) = (text(sent.get("decision")), text(sent.get("reason")));
    let decided = decide(&engine, &member, &request_id, decision, reason).await?;
    Ok(Json(json!({ "request": request_as_json(&decided) })).into_response())
}

/// Decides on the request, for the owner of the server or a member the lock trusts:
/// managing the dashboard isn't enough, a stolen account would approve itself.
pub async fn decide(
    engine: &AEngine,
    member: &InGuild,
    request_id: &str,
    decision: &str,
    reason: &str,
) -> Result<Model, Failure> {
    enter(member)?;
    let guild_id = member.guild_id.as_str();
    // Asked again: who is trusted can have changed a minute ago.
    let server = server::ask_server(guild_id).await?;
    let server = server.ok_or_else(|| Failure::unknown("api.discord_server_not_found"))?;
    if !is_trusted(&engine.db, &server, &member.session.user_id).await? {
        return Err(Failure::because(
            StatusCode::FORBIDDEN,
            "api.admin_lock_not_trusted",
        ));
    }
    let status = match decision {
        "APPROVED" => Status::Approved,
        "REJECTED" => Status::Rejected,
        _ => {
            let why = "api.appeal_decision_invalid";
            return Err(Failure::wrong(why));
        }
    };

    let by = Person::from(member);
    let is_approved = status == Status::Approved;
    let settled = settle(engine, &server, request_id, &by, is_approved, reason).await?;
    let Some(settled) = settled else {
        let why = said(current_lang(), "y1_adminlock_already_handled", &[]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    };
    Ok(settled.request)
}

/// A request once decided.
pub struct Settled {
    pub request: Model,
    /// Whether Discord did what was approved.
    pub is_applied: bool,
}

/// Writes the decision, does it on Discord and updates the messages about it; `None` when
/// it was taken already. Whether `by` may decide is checked by the caller, with
/// [`is_trusted`].
pub async fn settle(
    engine: &AEngine,
    server: &Server,
    request_id: &str,
    by: &Person,
    is_approved: bool,
    reason: &str,
) -> Result<Option<Settled>, Failure> {
    let (db, guild_id) = (&engine.db, server.id());
    let status = if is_approved {
        Status::Approved
    } else {
        Status::Rejected
    };
    // Two people deciding at once: only the first one is written.
    let changes = ActiveModel {
        status: Set(status),
        decided_by_user_id: Set(Some(by.id.clone())),
        decided_by_tag: Set(Some(by.tag.clone())),
        decision_reason: Set((!reason.is_empty()).then(|| reason.to_string())),
        decided_at: Set(Some(now())),
        updated_at: Set(now()),
        ..Default::default()
    };
    let decided = Entity::update_many()
        .set(changes)
        .filter(Column::Id.eq(request_id))
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::Status.eq(Status::Pending))
        .exec(db)
        .await?;
    let request = find_request(db, guild_id, request_id).await?;
    let Some(request) = request.filter(|_| decided.rows_affected > 0) else {
        return Ok(None);
    };

    let lang = language::spoken_on(db, guild_id).await;
    let mut is_applied = false;
    if is_approved {
        match give(&request, lang).await {
            Ok(()) => is_applied = true,
            Err(error) => {
                tracing::error!(?error, request_id, "demande approuvée mais non appliquée");
            }
        }
    }
    refresh(server, &request, lang).await;
    private_copies::refresh(engine, &request.id, &written(server, &request, lang)).await;
    // Those the TypeScript bot sent, only it knows.
    tell_bot_about(guild_id, ADMIN_LOCK, json!({ "requestId": request.id }));
    Ok(Some(Settled {
        request,
        is_applied,
    }))
}

/// Whether `user_id` owns the server or has one of the roles the lock trusts.
pub async fn is_trusted(db: &ADb, server: &Server, user_id: &str) -> Result<bool, Failure> {
    if server.belongs_to(user_id) {
        return Ok(true);
    }
    let key = (auto_mod_config::Column::GuildId, server.id());
    let trusted = read_column::<auto_mod_config::Entity, Option<Vec<String>>>(
        db,
        auto_mod_config::Column::AdminLockSecurityRoleIds,
        key,
    )
    .await?;
    let trusted = trusted.flatten().unwrap_or_default();
    if trusted.is_empty() {
        return Ok(false);
    }
    let member = server::ask_member(server.id(), user_id).await?;
    Ok(member.is_some_and(|member| trusted.iter().any(|role| member.has_role(role))))
}

/// Does on Discord what was asked.
async fn give(request: &Model, lang: Lang) -> Result<(), Failure> {
    let reason = said(lang, "y1_adminlock_reason_approved", &[]);
    let guild_id = request.guild_id.as_str();
    let permissions = Some(parse(&request.requested_permission_bits));
    let missing = || Failure::unknown("api.admin_lock_target_missing");
    match request.kind {
        Kind::MemberRoleGrant => {
            let role_id = request.target_role_id.as_deref().ok_or_else(missing)?;
            let user_id = request.target_member_id.as_deref().ok_or_else(missing)?;
            roles::give(guild_id, user_id, role_id, &reason).await?;
        }
        Kind::RolePermissionEdit => {
            let role_id = request.target_role_id.as_deref().ok_or_else(missing)?;
            let settings = RoleSettings {
                permissions,
                ..Default::default()
            };
            role_changes::edit(guild_id, role_id, &settings, &reason).await?;
        }
        Kind::RoleCreate => {
            let asked = request.pending_role_create_payload.as_ref();
            let asked = |name: &str| asked.and_then(|asked| asked.get(name));
            let settings = RoleSettings {
                name: asked("name").and_then(Value::as_str).map(str::to_string),
                permissions,
                color: asked("color").and_then(color),
                hoist: asked("hoist").and_then(Value::as_bool),
                mentionable: asked("mentionable").and_then(Value::as_bool),
                ..Default::default()
            };
            role_changes::create(guild_id, &settings, &reason).await?;
        }
    }
    Ok(())
}

/// A color as the bot takes it: a number, or `#5865f2`.
fn color(sent: &Value) -> Option<u32> {
    match sent {
        Value::String(text) => u32::from_str_radix(text.trim_start_matches('#'), 16).ok(),
        sent => sent.as_u64().and_then(|color| color.try_into().ok()),
    }
}
