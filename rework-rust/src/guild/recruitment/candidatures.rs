//! `…/recruitment/candidatures`: what the candidates sent.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{
    axum::{body::Body, http},
    prelude::*,
    translation::t,
};
use sea_orm::Condition;

use base_bot::relay::forward_to_bot;
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_questionnaires::{custom_form as form, recruitment_candidature as candidature};
use guild_core::access::{InGuild, Own};
use guild_recruitment_forms::{Doing, enter};

#[derive(Serialize)]
pub struct CandidaturesAnswer<'a> {
    pub candidatures: Vec<ShownCandidature<'a>>,
}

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
    let candidatures: Vec<_> = candidatures.iter().map(ShownCandidature::from).collect();
    Ok(Json(CandidaturesAnswer { candidatures }).into_response())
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

/// What a candidate sent, and what was decided of it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownCandidature<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub discord_id: Option<&'a str>,
    pub username: Option<&'a str>,
    pub email: Option<&'a str>,
    pub status: &'static str,
    pub step_index: i32,
    pub data: &'a Value,
    pub notes: Option<&'a str>,
    pub rejection_reason: Option<&'a str>,
    pub auto_rejected: bool,
    pub auto_reject_reason: Option<&'a str>,
    pub oral_result: Option<&'static str>,
    pub oral_notes: Option<&'a str>,
    pub ticket_channel_id: Option<&'a str>,
    pub assigned_tutor_id: Option<&'a str>,
    pub staff_member_id: Option<&'a str>,
    pub reapply_after: Option<IsoDate>,
    pub processed_by_user_id: Option<&'a str>,
    pub form_id: Option<&'a str>,
    pub custom_form_id: Option<&'a str>,
    pub created_at: IsoDate,
    pub updated_at: IsoDate,
}

impl<'a> From<&'a candidature::Model> for ShownCandidature<'a> {
    fn from(candidature: &'a candidature::Model) -> Self {
        Self {
            id: &candidature.id,
            guild_id: &candidature.guild_id,
            discord_id: candidature.discord_id.as_deref(),
            username: candidature.username.as_deref(),
            email: candidature.email.as_deref(),
            status: candidature.status.db_value(),
            step_index: candidature.step_index,
            data: &candidature.data,
            notes: candidature.notes.as_deref(),
            rejection_reason: candidature.rejection_reason.as_deref(),
            auto_rejected: candidature.auto_rejected,
            auto_reject_reason: candidature.auto_reject_reason.as_deref(),
            oral_result: candidature
                .oral_result
                .as_ref()
                .map(|result| result.db_value()),
            oral_notes: candidature.oral_notes.as_deref(),
            ticket_channel_id: candidature.ticket_channel_id.as_deref(),
            assigned_tutor_id: candidature.assigned_tutor_id.as_deref(),
            staff_member_id: candidature.staff_member_id.as_deref(),
            reapply_after: candidature.reapply_after.map(IsoDate),
            processed_by_user_id: candidature.processed_by_user_id.as_deref(),
            form_id: candidature.form_id.as_deref(),
            custom_form_id: candidature.custom_form_id.as_deref(),
            created_at: IsoDate(candidature.created_at),
            updated_at: IsoDate(candidature.updated_at),
        }
    }
}
