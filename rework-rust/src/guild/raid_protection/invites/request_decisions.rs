//! `POST /raid-protection/invite-requests/{request_id}/decision`: the invitation a member
//! asked for, made again by the bot when the staff agrees, and the member told.
// Bot: inviteGuardService.ts, `approveInviteRequest`, `rejectInviteRequest`.
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
    translation::{current_lang, t, with_lang},
};

use super::invite_requests::request_as_json;
use crate::{Doing, enter};
use base_database::db::now;
use base_discord::server_content::{
    channels,
    invitations::{self, Invitation, NewInvitation},
};
use base_web::{
    request::JsonBody,
    response::{Failure, answer_of},
};
use entities_protection::invite_approval_request::{ActiveModel, Column, Entity, Model};
use guild_core::{
    access::{InGuild, Own},
    language,
};
use guild_moderation::{bot_invitations, bot_texts::said};
use member_notifications::{
    kinds,
    sending::{Notice, Severity, Ways, send_or_log},
};

#[derive(Deserialize)]
pub struct RequestInPath {
    request_id: String,
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(RequestInPath { request_id }): Path<RequestInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let is_approved = sent.get("approved").and_then(Value::as_bool) == Some(true);
    let decided = decide(&engine, &member, &request_id, is_approved).await?;
    Ok(answer_of("request", request_as_json(&decided)))
}

/// Decides a request once: of two decisions sent together, the second is refused.
pub async fn decide(
    engine: &AEngine,
    member: &InGuild,
    request_id: &str,
    is_approved: bool,
) -> Result<Model, Failure> {
    let db = &engine.db;
    enter(db, member, Doing::Writing).await?;
    let user_id = &member.session.user_id;
    let decided = settle(db, &member.guild_id, user_id, request_id, is_approved).await?;
    decided.ok_or_else(|| {
        let why = t("api.raid_invite_request_handled");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    })
}

/// [`decide`] for `user_id`, whom the bot already let do it; `None` when the request isn't
/// waiting any more.
pub async fn settle(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    request_id: &str,
    is_approved: bool,
) -> Result<Option<Model>, DbErr> {
    let status = if is_approved { "APPROVED" } else { "REJECTED" };
    let decided = Entity::update_many()
        .set(ActiveModel {
            status: Set(status.to_string()),
            handled_by_id: Set(Some(user_id.to_string())),
            handled_at: Set(Some(now())),
            ..Default::default()
        })
        .filter(Column::Id.eq(request_id))
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::Status.eq("PENDING"))
        .exec_with_returning(db)
        .await?;
    let Some(request) = decided.into_iter().next() else {
        return Ok(None);
    };

    // To the end, even when the page is closed meanwhile: it is decided for good.
    let kept = request.clone();
    let work = follow(db.clone(), request, is_approved);
    let followed = tokio::spawn(with_lang(current_lang(), work)).await;
    Ok(Some(followed.unwrap_or_else(|error| {
        tracing::error!(%error, "suite d'une demande d'invitation interrompue");
        kept
    })))
}

/// Makes the invitation and tells who asked for it.
async fn follow(db: ADb, mut request: Model, is_approved: bool) -> Model {
    let lang = language::spoken_on(&db, &request.guild_id).await;
    let made = if is_approved {
        let id = [("id", request.id.as_str())];
        let reason = said(lang, "x7_inviteguard_approved_reason", &id);
        make(&db, &request, &reason).await
    } else {
        None
    };
    if let Some(made) = &made {
        let noted = ActiveModel {
            approved_invite_code: Set(Some(made.code.clone())),
            ..request.clone().into()
        };
        match noted.update(&db).await {
            Ok(noted) => request = noted,
            Err(error) => tracing::error!(%error, "code de l'invitation approuvée non noté"),
        }
    }
    let message = match &made {
        Some(made) => said(
            lang,
            "x7_inviteguard_approved_notify",
            &[("url", &made.url())],
        ),
        None if is_approved => said(lang, "x7_inviteguard_approved_failed_notify", &[]),
        None => said(lang, "x7_inviteguard_rejected_notify", &[]),
    };
    let notice = Notice {
        guild_id: &request.guild_id,
        user_id: &request.creator_id,
        kind: &kinds::INVITATION_UPDATED,
        title: &said(lang, "x7_inviteguard_notify_title", &[]),
        message: &message,
        severity: Severity::Info,
        link: None,
        actor_id: None,
        data: None,
    };
    send_or_log(&db, notice, Ways::default()).await;
    request
}

/// The invitation as it was asked for; none when Discord refuses it, or when its channel
/// is gone.
async fn make(db: &ADb, request: &Model, reason: &str) -> Option<Invitation> {
    let guild_id = request.guild_id.as_str();
    let asked = NewInvitation {
        max_age: u32::try_from(request.max_age_sec).unwrap_or(0),
        max_uses: u32::try_from(request.max_uses).unwrap_or(0),
        temporary: request.temporary,
        unique: true,
    };
    let made = async {
        if !channels::is_of_server(&request.channel_id, guild_id).await? {
            return Ok(None);
        }
        let made = invitations::create(&request.channel_id, asked, reason).await?;
        Ok::<_, base_discord::DiscordError>(Some(made))
    };
    let made = made.await.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "invitation approuvée non recréée");
        None
    })?;
    let source = bot_invitations::source_of("Validation", "Staff");
    bot_invitations::note(db, guild_id, &made, source).await;
    Some(made)
}
