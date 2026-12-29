//! `POST /tutoring/periods/{period_id}/decision`: how a tutoring ends.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{account_of, check_ongoing, coached, told};
use crate::{
    note, settings,
    tutoring_changes::{BY_TUTORING, LONGEST_TEXT, non_empty_text, refused},
    tutoring_sheet::{TutoringInPath, answer},
};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use entities_settings::dashboard_feature_user_access as granted;
use entities_team::testing_period as period;
use guild_core::access::{InGuild, Own};
use guild_staff_file::{Team, end_trial};

/// Refuses to end with a success, before the shortest length the server set, a trial that
/// no administrator forces: `if_too_short` is the status it answers.
pub(crate) async fn check_length(
    db: &ADb,
    member: &InGuild,
    (data_id, tutoring): (&str, &period::Model),
    is_forced: bool,
    if_too_short: StatusCode,
) -> Result<(), Failure> {
    let is_admin = member.access.can_manage_settings();
    let least = settings::of_server(db, data_id).await?.min_test_days;
    let days = (now() - tutoring.start_date).num_days().max(0);
    if days < i64::from(least) && !is_forced {
        let why = t("api.tutoring_too_short")
            .replacen("{}", &days.to_string(), 1)
            .replacen("{}", &least.to_string(), 1);
        let said = json!({ "error": why, "canForce": is_admin });
        return Err(Failure::Refused(if_too_short, said));
    }
    if is_forced && !is_admin {
        return Err(refused(
            StatusCode::FORBIDDEN,
            "api.tutoring_force_admins_only",
        ));
    }
    Ok(())
}

/// `POST /tutoring/periods/{period_id}/decision`: `{ status, notes?, force? }`.
pub async fn decide(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TutoringInPath { period_id }): Path<TutoringInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let why = "api.tutoring_decision_coaches_only";
    let entered = coached(db, &member, &period_id, why).await?;
    let tutoring = &entered.tutoring;
    check_ongoing(tutoring)?;
    let has_passed = passed_sent(&body)?;
    let is_forced = body.get("force") == Some(&Value::Bool(true));
    if has_passed {
        let whose = (entered.data_id.as_str(), tutoring);
        check_length(db, &member, whose, is_forced, StatusCode::CONFLICT).await?;
    }
    let notes = non_empty_text(body.get("notes"), LONGEST_TEXT);
    let team = Team::of(&engine, &member.guild_id).await;
    let ended = end_trial(&team, &tutoring.id, has_passed, notes.as_deref()).await?;
    let unlocked: &[String] = if has_passed {
        unlock_modules(db, &entered.data_id, &ended).await?
    } else {
        &[]
    };

    let status = ended.status.db_value();
    let forced = if is_forced { " [FORCÉ]" } else { "" };
    let mut details = format!("Tutorat de {}.", entered.newcomer_name);
    if !unlocked.is_empty() {
        details.push_str(&format!(" Modules débloqués : {}.", unlocked.join(", ")));
    }
    let action = format!("Fin de tutorat ({status}){forced}");
    note(db, &member, &action, &details).await;
    told(&engine, &member.guild_id).await;
    Ok(answer(db, &entered).await?)
}

/// The decision sent: whether the newcomer passed.
pub(crate) fn passed_sent(body: &Value) -> Result<bool, Failure> {
    match body.get("status").and_then(Value::as_str) {
        Some("PASSED") => Ok(true),
        Some("FAILED") => Ok(false),
        _ => Err(refused(
            StatusCode::BAD_REQUEST,
            "api.tutoring_decision_unknown",
        )),
    }
}

/// Opens to the newcomer, under their own name, the modules planned for a success.
async fn unlock_modules<'a>(
    db: &ADb,
    data_id: &str,
    tutoring: &'a period::Model,
) -> Result<&'a [String], DbErr> {
    let keys = tutoring.unlock_feature_keys.as_deref().unwrap_or_default();
    if keys.is_empty() {
        return Ok(&[]);
    }
    let Some(user_id) = account_of(db, tutoring).await? else {
        return Ok(&[]);
    };
    let rights = keys.iter().map(|key| granted::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.clone()),
        feature_key: Set(key.clone()),
        can_view: Set(true),
        can_moderate: Set(true),
        source: Set(BY_TUTORING.to_string()),
        source_id: Set(Some(tutoring.id.clone())),
        created_at: Set(now()),
    });
    granted::Entity::insert_many(rights)
        .on_conflict(
            sea_query::OnConflict::columns([
                granted::Column::GuildId,
                granted::Column::UserId,
                granted::Column::FeatureKey,
            ])
            .update_columns([
                granted::Column::CanView,
                granted::Column::CanModerate,
                granted::Column::Source,
                granted::Column::SourceId,
            ])
            .to_owned(),
        )
        .exec_without_returning(db)
        .await?;
    Ok(keys)
}
