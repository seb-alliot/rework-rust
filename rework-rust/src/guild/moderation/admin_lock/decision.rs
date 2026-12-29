//! `POST /admin-lock/{request_id}/decide`: approves or refuses an administrator
//! permission the lock held back, does it on Discord, then writes the message of the
//! staff again.
// Bot: adminLockService.ts, `decideAdminLockRequest`.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{Lang, current_lang, t},
    utils::aliases::ADb,
};

use super::{RequestInPath, enter, find_request, request_as_json};
use crate::bot_texts::said;
use base_bot::told::after_write::{ADMIN_LOCK, tell_bot_about};
use base_database::db::{now, read_column};
use base_discord::{
    members::roles,
    requests::messages::{
        Embed, Message,
        components::{Button, Component, Style},
        edit, is_there,
    },
    rights::permissions::{names, parse},
    server_content::{
        role_changes::{self, RoleSettings},
        server::{self, Server},
    },
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::iso_date, sent_values::text};
use entities_kotbo_admin::admin_permission_request::{
    ActiveModel, AdminPermissionRequestStatus as Status, AdminPermissionRequestType as Kind,
    Column, Entity, Model,
};
use entities_protection::auto_mod_config;
use guild_core::{
    access::{InGuild, Own},
    language,
};

const MOST_PERMISSIONS: usize = 15;

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(RequestInPath { request_id }): Path<RequestInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let (decision, reason) = (text(sent.get("decision")), text(sent.get("reason")));
    let decided = decide(&engine.db, &member, &request_id, decision, reason).await?;
    Ok(Json(json!({ "request": request_as_json(&decided) })).into_response())
}

/// Decides on the request, for the owner of the server or a member the lock trusts:
/// managing the dashboard isn't enough, a stolen account would approve itself.
pub async fn decide(
    db: &ADb,
    member: &InGuild,
    request_id: &str,
    decision: &str,
    reason: &str,
) -> Result<Model, Failure> {
    enter(member)?;
    let guild_id = member.guild_id.as_str();
    // Asked again: who is trusted can have changed a minute ago.
    let server = server::ask_server(guild_id).await?;
    let server =
        server.ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.discord_server_not_found"))?;
    if !is_trusted(db, &server, &member.session.user_id).await? {
        return Err(refused(StatusCode::FORBIDDEN, "api.admin_lock_not_trusted"));
    }
    let status = match decision {
        "APPROVED" => Status::Approved,
        "REJECTED" => Status::Rejected,
        _ => {
            let why = "api.appeal_decision_invalid";
            return Err(refused(StatusCode::BAD_REQUEST, why));
        }
    };

    // Two people deciding at once: only the first one is written.
    let is_approved = status == Status::Approved;
    let changes = ActiveModel {
        status: Set(status),
        decided_by_user_id: Set(Some(member.session.user_id.clone())),
        decided_by_tag: Set(Some(member.session.username.clone())),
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
        let why = said(current_lang(), "y1_adminlock_already_handled", &[]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    };

    let lang = language::spoken_on(db, guild_id).await;
    if is_approved && let Err(error) = give(&request, lang).await {
        tracing::error!(?error, request_id, "demande approuvée mais non appliquée");
    }
    refresh(&server, &request, lang).await;
    // The bot alone knows which private messages carry the buttons.
    tell_bot_about(guild_id, ADMIN_LOCK, json!({ "requestId": request.id }));
    Ok(request)
}

/// Whether `user_id` owns the server or has one of the roles the lock trusts.
async fn is_trusted(db: &ADb, server: &Server, user_id: &str) -> Result<bool, Failure> {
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
    let missing = || refused(StatusCode::NOT_FOUND, "api.admin_lock_target_missing");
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

async fn refresh(server: &Server, request: &Model, lang: Lang) {
    let (Some(channel_id), Some(message_id)) = (
        request.staff_channel_id.as_deref(),
        request.staff_message_id.as_deref(),
    ) else {
        return;
    };
    let refreshed = async {
        if is_there(channel_id, message_id).await? {
            edit(channel_id, message_id, &written(server, request, lang)).await?;
        }
        Ok::<_, Failure>(())
    };
    if let Err(error) = refreshed.await {
        let request_id = &request.id;
        tracing::warn!(?error, request_id, "message d'une demande non mis à jour");
    }
}

fn written(server: &Server, request: &Model, lang: Lang) -> Message {
    let embed = Embed {
        title: said(lang, "y1_adminlock_request_title", &[]),
        description: Some(lines(request, lang).join("\n")),
        color: match request.status {
            Status::Pending => 0xf5_9e_0b,
            Status::Approved => 0x22_c5_5e,
            Status::Rejected => 0xef_44_44,
            Status::Expired => 0x7f_1d_1d,
        },
        footer: Some(said(
            lang,
            "y1_adminlock_request_footer",
            &[("id", &request.id), ("guild", &server.name)],
        )),
        timestamp: iso_date(&request.created_at),
        ..Embed::default()
    };
    let is_decided = request.status != Status::Pending;
    let button = |step: &str, label: &str, emoji: &str, style: Style| {
        let id = format!("adminlock:{step}:{}", request.id);
        Button::new(style, id, said(lang, label, &[]))
            .with_emoji(emoji)
            .disabled(is_decided)
    };
    let buttons = vec![
        button(
            "approve",
            "y1_adminlock_button_approve",
            "✅",
            Style::Success,
        ),
        button("reject", "y1_adminlock_button_reject", "❌", Style::Danger),
    ];
    Message::embed(embed).with_components(vec![Component::buttons(buttons)])
}

fn lines(request: &Model, lang: Lang) -> Vec<String> {
    let line = |key: &str, name: &str, value: &str| said(lang, key, &[(name, value)]);
    let filled = |value: &Option<String>| value.clone().filter(|value| !value.is_empty());
    let kind = match request.kind {
        Kind::RoleCreate => "y1_adminlock_type_role_create",
        Kind::RolePermissionEdit => "y1_adminlock_type_permission_edit",
        Kind::MemberRoleGrant => "y1_adminlock_type_member_grant",
    };
    let mut lines = vec![line(
        "y1_adminlock_line_type",
        "type",
        &said(lang, kind, &[]),
    )];
    if let Some(mut role) = filled(&request.target_role_name) {
        if let Some(id) = filled(&request.target_role_id) {
            role = format!("{role} (`{id}`)");
        }
        lines.push(line("y1_adminlock_line_role", "role", &role));
    }
    if let Some(user_id) = filled(&request.target_member_id) {
        lines.push(line("y1_adminlock_line_target", "userId", &user_id));
    }
    let who = match request.requested_by_user_id.as_str() {
        "mcp" => said(lang, "y1_adminlock_mcp_agent", &[]),
        user_id => match filled(&request.requested_by_tag) {
            Some(tag) => format!("<@{user_id}> ({tag})"),
            None => format!("<@{user_id}>"),
        },
    };
    lines.push(line("y1_adminlock_line_requested_by", "who", &who));
    lines.push(line("y1_adminlock_line_via", "via", &request.requested_via));
    if let Some(reason) = filled(&request.request_reason) {
        lines.push(line("y1_adminlock_line_reason", "reason", &reason));
    }
    let mut permissions = names(parse(&request.requested_permission_bits));
    permissions.truncate(MOST_PERMISSIONS);
    let permissions = permissions.join(", ");
    lines.push(line(
        "y1_adminlock_line_permissions",
        "permissions",
        &permissions,
    ));
    if request.status != Status::Pending
        && let Some(user_id) = filled(&request.decided_by_user_id)
    {
        let status = request.status.db_value();
        let decision = [("status", status), ("userId", user_id.as_str())];
        let decision = said(lang, "y1_adminlock_line_decision", &decision);
        lines.push(match filled(&request.decision_reason) {
            Some(why) => format!("{decision} - {why}"),
            None => decision,
        });
    }
    lines
}
