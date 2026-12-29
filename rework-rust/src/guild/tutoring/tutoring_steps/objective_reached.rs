//! `PUT /tutoring/periods/{period_id}/objectives/{item_id}`: where the newcomer is with an
//! objective.
use runique::prelude::serde_json::Value;
use runique::{prelude::*, utils::aliases::ADb};

use super::{account_of, check_ongoing, coached};
use crate::{note, ongoing_in_full::ShownState, overview::applies_to, tutoring_changes::refused};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::now;
use base_discord::{members::roles, server_content::server};
use base_web::{request::JsonBody, response::Failure};
use entities_team::{
    testing_period as period,
    tutoring_checklist_progress::{self as progress, TutoringItemState},
    tutoring_item as objective,
};
use guild_core::access::Own;

#[derive(Deserialize)]
pub struct StepInPath {
    period_id: String,
    item_id: String,
}

/// What reaching an objective gave.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Unlocked<'a> {
    roles: Vec<&'a str>,
    dashboard_section: Option<&'a str>,
}

#[derive(Serialize)]
struct StepAnswer<'a> {
    progress: ShownState<'a>,
    unlocked: Unlocked<'a>,
}

/// `PUT /tutoring/periods/{period_id}/objectives/{item_id}`: `{ state }`. An objective
/// reached gives its roles.
pub async fn note_objective(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(StepInPath { period_id, item_id }): Path<StepInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let why = "api.tutoring_objectives_coaches_only";
    let entered = coached(db, &member, &period_id, why).await?;
    let tutoring = &entered.tutoring;
    check_ongoing(tutoring)?;
    let state = body.get("state").and_then(Value::as_str);
    let state: TutoringItemState = state
        .and_then(|state| state.parse().ok())
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.tutoring_state_unknown"))?;
    let aimed =
        search!(objective::Entity => Id eq item_id.as_str(), GuildId eq entered.data_id.as_str())
            .first(db)
            .await?
            .filter(|objective| applies_to(objective, tutoring))
            .ok_or_else(|| {
                refused(
                    StatusCode::NOT_FOUND,
                    "api.tutoring_objective_not_in_tutoring",
                )
            })?;

    let is_reached = state == TutoringItemState::Acquired;
    let noted = progress::Entity::insert(progress::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        period_id: Set(tutoring.id.clone()),
        item_id: Set(aimed.id.clone()),
        state: Set(state),
        completed_at: Set(is_reached.then(now)),
        completed_by_user_id: Set(Some(member.session.user_id.clone())),
        created_at: Set(now()),
        updated_at: Set(now()),
    })
    .on_conflict(
        sea_query::OnConflict::columns([progress::Column::PeriodId, progress::Column::ItemId])
            .update_columns([
                progress::Column::State,
                progress::Column::CompletedAt,
                progress::Column::CompletedByUserId,
                progress::Column::UpdatedAt,
            ])
            .to_owned(),
    )
    .exec_with_returning(db)
    .await?;

    let mut unlocked = Unlocked::default();
    if is_reached {
        let section = aimed.grant_dashboard_section.as_deref();
        unlocked = Unlocked {
            roles: give_roles(db, &member.guild_id, tutoring, &aimed).await?,
            dashboard_section: section.filter(|section| !section.is_empty()),
        };
        if !unlocked.roles.is_empty() || unlocked.dashboard_section.is_some() {
            let details = format!(
                "{} · « {} » → rôles: {}, section: {}",
                entered.newcomer_name,
                aimed.title,
                unlocked.roles.len(),
                unlocked.dashboard_section.unwrap_or("aucune"),
            );
            note(db, &member, "Déblocage automatique tutorat", &details).await;
        }
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    let answer = StepAnswer {
        progress: (&noted).into(),
        unlocked,
    };
    Ok(Json(answer).into_response())
}

/// Gives the newcomer the roles of an objective they don't have yet. One Discord refuses
/// is left out of those given.
async fn give_roles<'a>(
    db: &ADb,
    guild_id: &str,
    tutoring: &period::Model,
    aimed: &'a objective::Model,
) -> Result<Vec<&'a str>, DbErr> {
    let wanted = aimed.grant_role_ids.as_deref().unwrap_or_default();
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let Some(user_id) = account_of(db, tutoring).await? else {
        return Ok(Vec::new());
    };
    let newcomer = match server::ask_member(guild_id, &user_id).await {
        Ok(Some(newcomer)) => newcomer,
        Ok(None) => return Ok(Vec::new()),
        Err(error) => {
            tracing::warn!(%error, guild_id, "personne tutorée illisible, rôles non donnés");
            return Ok(Vec::new());
        }
    };
    let reason = format!("Tutorat validé : {}", aimed.title);
    let mut given = Vec::new();
    for role_id in wanted.iter().filter(|role_id| !newcomer.has_role(role_id)) {
        match roles::give(guild_id, &user_id, role_id, &reason).await {
            Ok(()) => given.push(role_id.as_str()),
            Err(error) => tracing::warn!(%error, guild_id, role_id, "rôle d'objectif non donné"),
        }
    }
    Ok(given)
}
