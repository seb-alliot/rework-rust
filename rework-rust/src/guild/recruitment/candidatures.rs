//! `…/recruitment/candidatures`: what the candidates sent.
use runique::prelude::serde_json::{Value, json};
use runique::{
    axum::{body::Body, http},
    prelude::*,
    translation::t,
};
use sea_orm::Condition;

use crate::{
    bot::relay::forward_to_bot,
    cache::shared_with_bot::forget_server_at_once,
    common::{format::iso_date, response::Failure},
    entities::{custom_form as form, recruitment_candidature as candidature},
    guild::{
        access::{InGuild, Own},
        recruitment_forms::{Doing, enter},
    },
};

/// `GET /recruitment/candidatures`: every candidature, the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    let candidatures = candidature::Entity::find()
        .filter(candidature::Column::GuildId.eq(data_id))
        .order_by_desc(candidature::Column::CreatedAt)
        .all(db)
        .await?;
    let candidatures: Vec<Value> = candidatures.iter().map(shown).collect();
    Ok(Json(json!({ "candidatures": candidatures })).into_response())
}

#[derive(Deserialize)]
pub struct CandidatureInPath {
    candidature_id: String,
}

/// `DELETE /recruitment/candidatures/{candidature_id}`. A position that closes
/// by itself once enough candidates wait may open again: the bot then takes
/// the request, to redraw its panels on Discord.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CandidatureInPath { candidature_id }): Path<CandidatureInPath>,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Removing).await?;
    let found: Option<Option<String>> = candidature::Entity::find_by_id(candidature_id.as_str())
        .select_only()
        .column(candidature::Column::CustomFormId)
        .filter(candidature::Column::GuildId.eq(data_id))
        .into_tuple()
        .one(db)
        .await?;
    let Some(form_id) = found else {
        let why = t("api.candidature_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    if let Some(form_id) = form_id {
        let closes_itself = Condition::any()
            .add(form::Column::MaxPendingCandidatures.is_not_null())
            .add(form::Column::MaxAcceptedCandidatures.is_not_null())
            .add(form::Column::AutoClosedReason.is_not_null());
        let counted = form::Entity::find_by_id(form_id)
            .filter(form::Column::IsRecruitment.eq(true))
            .filter(closes_itself)
            .count(db)
            .await?;
        if counted > 0 {
            return Ok(forward_to_bot(request).await);
        }
    }

    candidature::Entity::delete_by_id(candidature_id)
        .exec(db)
        .await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

fn shown(candidature: &candidature::Model) -> Value {
    json!({
        "id": candidature.id,
        "guildId": candidature.guild_id,
        "discordId": candidature.discord_id,
        "username": candidature.username,
        "email": candidature.email,
        "status": candidature.status.db_value(),
        "stepIndex": candidature.step_index,
        "data": candidature.data,
        "notes": candidature.notes,
        "rejectionReason": candidature.rejection_reason,
        "autoRejected": candidature.auto_rejected,
        "autoRejectReason": candidature.auto_reject_reason,
        "oralResult": candidature.oral_result.as_ref().map(|result| result.db_value()),
        "oralNotes": candidature.oral_notes,
        "ticketChannelId": candidature.ticket_channel_id,
        "assignedTutorId": candidature.assigned_tutor_id,
        "staffMemberId": candidature.staff_member_id,
        "reapplyAfter": candidature.reapply_after.as_ref().map(iso_date),
        "processedByUserId": candidature.processed_by_user_id,
        "formId": candidature.form_id,
        "customFormId": candidature.custom_form_id,
        "createdAt": iso_date(&candidature.created_at),
        "updatedAt": iso_date(&candidature.updated_at),
    })
}
