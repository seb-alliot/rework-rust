//! The message of the staff about a request, with its buttons.
// Bot: adminLockService.ts, `buildRequestEmbed`.
use runique::{prelude::*, translation::Lang};

use crate::bot_texts::said;
use base_discord::{
    requests::messages::{
        Embed, Message,
        components::{Button, Component, Style},
        edit, is_there,
    },
    rights::permissions::{names, parse},
    server_content::server::Server,
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_kotbo_admin::admin_permission_request::{
    AdminPermissionRequestStatus as Status, AdminPermissionRequestType as Kind, Model,
};

const MOST_PERMISSIONS: usize = 15;

/// Writes the message again as the request is now.
pub(super) async fn refresh(server: &Server, request: &Model, lang: Lang) {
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

pub(super) fn written(server: &Server, request: &Model, lang: Lang) -> Message {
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
