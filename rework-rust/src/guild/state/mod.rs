//! `/api/dashboard/guilds/{guild_id}/state`: all the dashboard needs to open a
//! server.
mod catalog;
mod lists;
mod settings;
mod trends;

pub use self::settings::runtime;

use runique::translation::t;
use runique::{prelude::*, utils::aliases::ADb};
use serde_json::{Value, json};

use super::{
    access::InGuild,
    features::{self, rights},
    journal,
    moderation::{regulation, reports, sanctions, tables},
    modules::{plan, states},
    not_found, staff,
};
use crate::{
    common::{format::iso_date, response::json_error},
    discord::{DiscordError, server},
    entities::guild,
    settings::SETTINGS,
};

#[derive(Deserialize)]
pub struct StateQuery {
    /// `overview`: without the lists the home page doesn't show.
    scope: Option<String>,
}

pub async fn state(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<StateQuery>,
) -> Response {
    let overview = asked.scope.as_deref() == Some("overview");
    match build(&engine.db, &member, overview).await {
        Ok(Some(state)) => Json(state).into_response(),
        Ok(None) => not_found(),
        Err(cause) => {
            tracing::error!(error = %cause, guild_id = member.guild_id, "état du serveur illisible");
            json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                &t("api.state_unreadable"),
            )
        }
    }
}

/// The state the home page needs, without its lists, for the pages in Tera.
pub async fn overview(db: &ADb, member: &InGuild) -> Result<Option<Value>, DbErr> {
    build(db, member, true).await
}

/// `None` for a server the database doesn't know.
async fn build(db: &ADb, member: &InGuild, overview: bool) -> Result<Option<Value>, DbErr> {
    let (id, user_id) = (member.guild_id.as_str(), member.session.user_id.as_str());
    let access = member.access;
    let Some(guild) = guild::Entity::find_by_id(id.to_string()).one(db).await? else {
        return Ok(None);
    };

    let mut stored = features::stored(db, id).await?;
    let lines: Vec<(&str, bool)> = stored
        .iter()
        .map(|feature| (feature.key.as_str(), feature.enabled))
        .collect();
    let declared = states::declared(db, &guild, &lines).await?;
    let plan = plan::plan_of(&guild);
    let running = states::running(&declared, plan);
    features::complete(db, id, &mut stored, &declared).await?;

    // Without Discord, the page still opens with what the database holds.
    let (server, me) = tokio::join!(server::server(id), server::member(id, user_id));
    let server = server.map_err(warn).ok();
    let me = me.map_err(warn).ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let me = me
        .as_deref()
        .and_then(Option::as_ref)
        .filter(|_| server.is_some());

    let mut rights = rights::of_member(db, id, access, user_id, server, me, &stored).await?;
    rights.insert(
        "ticket_reviews".to_string(),
        rights::ticket_reviews(
            guild.ticket_satisfaction_log_channel_id.as_deref(),
            server,
            me,
        ),
    );

    let full = !overview;
    let days = trends::last_days();
    let (runtime, audit, sanctions, reports, rules, stats, tables, staff_roles, own) = tokio::try_join!(
        settings::runtime(db, id),
        journal::latest(db, id, overview),
        when(full, sanctions::latest(db, id)),
        when(full, reports::latest(db, id)),
        when(full, regulation::articles(db, id)),
        trends::stats(db, id, &days),
        when(full, tables::all(db, id)),
        when(full, staff::roles(db, &guild)),
        settings::own_settings(db, id),
    )?;

    // Each page reads its part of the state, sent whole: a section closed to
    // the member must not be in it at all.
    let may_read =
        |key: &str| access.can_manage_settings() || rights.get(key).is_none_or(|r| r.can_view);
    let interactions = |key: &str| match key {
        "sanctions" => sanctions.len(),
        "activity" => audit.len(),
        _ => 0,
    };
    let audit_shown: Vec<&Value> = audit
        .iter()
        .filter(|entry| may_read(journal::section_of(entry)))
        .collect();
    let automations = sanctions.len() + audit.len();
    let analytics = trends::analytics(&days, &stats, automations, may_read("analytics"));
    let modules = catalog::modules_of(&guild, plan, &running, interactions);
    let moderation = if may_read("sanctions") {
        json!({ "sanctions": sanctions, "sanctionReports": reports, "sanctionTables": tables })
    } else {
        json!({ "sanctions": [], "sanctionReports": [], "sanctionTables": [] })
    };

    let mut state = own;
    for part in [
        settings::channels_of(&guild),
        settings::switches(&guild, &running),
        settings::preferences(&guild, &runtime),
        lists::lists(server.filter(|_| full)),
        moderation,
        json!({
            "guildName": server
                .map_or_else(|| format!("Serveur {id}"), |server| server.name.clone()),
            "plan": plan,
            "trialEndsAt": guild.stripe_current_period_end.as_ref()
                .filter(|_| guild.stripe_subscription_status.as_deref() == Some("trialing"))
                .map(iso_date),
            "onboardingRequired": SETTINGS.onboarding && guild.onboarding_completed_at.is_none(),
            "onboardingCanFinishWithoutPayment":
                !SETTINGS.sells_plans || plan::is_served(&guild),
            "modules": modules,
            "moduleStates": running,
            "staffRoleIds": staff_roles,
            // The bot alone knows its commands: they come with their own block.
            "commandCatalog": [],
            "access": {
                "level": access.level(),
                "canModerateContent": access.can_moderate(),
                "canManageSettings": access.can_manage_settings(),
            },
            "featureAccess": rights,
            "auditTrail": audit_shown,
            "regulationRules": rules,
            "analytics": analytics,
            "member": server.zip(me).map(|(server, me)| lists::member(server, me)),
        }),
    ] {
        if let Value::Object(part) = part {
            state.extend(part);
        }
    }
    Ok(Some(state.into()))
}

/// What `ask` brings back, nothing when it isn't `wanted`.
async fn when<T>(
    wanted: bool,
    ask: impl Future<Output = Result<Vec<T>, DbErr>>,
) -> Result<Vec<T>, DbErr> {
    if wanted { ask.await } else { Ok(Vec::new()) }
}

fn warn(error: DiscordError) {
    tracing::warn!(%error, "serveur Discord illisible");
}
