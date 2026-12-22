//! `/api/dashboard/guilds/{guild_id}/analytics`: what the readers of the
//! statistics keep there. The views they saved, the notes they put on the
//! curves, the alerts and the reports they asked for, and the questions the
//! free plan counts.
//!
//! The statistics themselves stay with the bot.
pub mod alerts;
pub mod annotations;
pub mod questions;
pub mod report_schedules;
pub mod saved_views;

use runique::{prelude::*, translation::t, utils::aliases::ADb};
use serde_json::{Value, json};

use crate::{
    common::{db::read_column, response::Failure},
    entities::guild,
    guild::{
        access::InGuild,
        features::{rights::Rights, sections::Sections},
        modules::plan::{FREE, plan_named},
    },
};

/// The module, and its section.
const ANALYTICS: &str = "analytics";

/// The member's rights on the statistics. Refuses a server where they are
/// off, and a member whose role hides the section.
async fn enter(db: &ADb, member: &InGuild) -> Result<Rights, Failure> {
    let rights = Sections::of(db, member, ANALYTICS).await?.rights(ANALYTICS);
    if member.access.can_manage_settings() || rights.can_view {
        Ok(rights)
    } else {
        let why = t("api.analytics_access_required");
        Err(Failure::refused(StatusCode::FORBIDDEN, &why))
    }
}

/// Whether the server is on the free plan, which reads the views and the
/// notes without writing them. A server the database doesn't know is.
async fn is_on_free_plan(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let plan: Option<String> =
        read_column::<guild::Entity, _>(db, guild::Column::Plan, (guild::Column::Id, guild_id))
            .await?;
    Ok(plan.is_none_or(|plan| plan_named(&plan) == FREE))
}

/// The page offers the paid plan when it reads `plan_required`.
fn paid_plan_only() -> Failure {
    Failure::Refused(
        StatusCode::PAYMENT_REQUIRED,
        json!({ "error": "plan_required", "message": t("api.analytics_paid_plan_only") }),
    )
}

/// Refuses a write on a server of the free plan.
async fn enter_to_write(db: &ADb, member: &InGuild) -> Result<Rights, Failure> {
    let rights = enter(db, member).await?;
    if is_on_free_plan(db, &member.guild_id).await? {
        return Err(paid_plan_only());
    }
    Ok(rights)
}

/// Entry for what only those who set the statistics up may write: alerts and
/// reports. Rights come before the plan, as in the bot.
async fn enter_to_configure(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = enter(db, member).await?;
    if !member.access.can_manage_settings() && !rights.can_configure {
        let why = t("api.admins_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    if is_on_free_plan(db, &member.guild_id).await? {
        return Err(paid_plan_only());
    }
    Ok(())
}

/// A Discord identifier, 17 to 20 digits; `None` for anything else.
fn discord_id(sent: Option<&Value>) -> Option<String> {
    let id = sent?.as_str()?;
    let has_the_form =
        (17..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
    has_the_form.then(|| id.to_string())
}

/// The first `most` Discord identifiers of a list, each once.
fn discord_ids(sent: Option<&Value>, most: usize) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for one in sent.and_then(Value::as_array).into_iter().flatten() {
        if let Some(id) = discord_id(Some(one))
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    ids.truncate(most);
    ids
}

/// The whole number nearest to `number`, a half going up as in JavaScript.
fn rounded(number: f64) -> f64 {
    (number + 0.5).floor()
}
