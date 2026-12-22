//! `…/recruitment/candidatures`: what the candidates sent.
use runique::prelude::*;
use serde_json::{Value, json};

use crate::{
    common::{format::iso_date, response::Failure},
    entities::recruitment_candidature as candidature,
    guild::{
        access::InGuild,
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
