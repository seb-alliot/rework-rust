//! `POST /automod/simulate`: a rule of the filters, not saved yet, played again on the
//! messages the server kept: how many it would have stopped, whose and where, and what it
//! changes to the one in service. Nothing is written.
// Bot: automodSimulation.ts, ruleSimulationService.ts.
mod history;
pub mod matching;
mod report;
mod rule;

use std::time::Instant;

use runique::chrono::TimeDelta;
use runique::chrono_tz::Tz;
use runique::{
    aliases::ADb,
    axum::{body::Body, http},
    prelude::{serde_json::Value, *},
    translation::{current_lang, t},
};

pub use self::{history::is_covered, rule::is_about_scams};
use self::{
    history::{History, staff_of},
    report::{Diff, Scene, Summary, days_until},
    rule::Rule,
};
use crate::AUTOMOD;
use base_bot::relay::forward_to_bot;
use base_database::db::{now, read_column};
use base_scheduling::time_zones::zone_of;
use base_web::{request::json_and_request, response::Failure};
use base_writing::{format::iso_date, sent_values::number};
use entities_servers::guild;
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
};

const MOST_DAYS: f64 = 30.0;
const USUAL_DAYS: f64 = 7.0;

/// The section of the journals: a simulation shows messages of the past.
const JOURNALS: &str = "logs";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Simulation {
    window: Window,
    timezone: &'static str,
    scanned: usize,
    exempted: usize,
    /// Whether older messages were left out.
    truncated: bool,
    approximate: bool,
    draft: Summary,
    baseline: Option<Summary>,
    diff: Option<Diff>,
    duration_ms: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Window {
    days: i64,
    from: String,
    to: String,
    first_message_at: Option<String>,
}

/// `{ rule, baseline?, days, tz? }`
pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    request: http::Request<Body>,
) -> Result<Response, Response> {
    let (sent, request) = json_and_request(request).await?;
    if is_about_scams(sent.get("rule")) || is_about_scams(sent.get("baseline")) {
        return Ok(forward_to_bot(request).await);
    }
    let simulation = simulate(&engine, &member, &sent).await;
    let simulation = simulation.map_err(IntoResponse::into_response)?;
    Ok(Json(simulation).into_response())
}

/// Plays the rule sent. One about scams belongs to the bot: see `is_about_scams`.
pub async fn simulate(
    engine: &AEngine,
    member: &InGuild,
    sent: &Value,
) -> Result<Simulation, Failure> {
    let started_at = Instant::now();
    let db = &engine.db;
    check(db, member).await?;
    let tried = Rule::read(sent.get("rule").unwrap_or(&Value::Null))?;
    let in_service = sent.get("baseline").filter(|rule| !rule.is_null());
    let in_service = in_service.map(Rule::read).transpose()?;
    let guild_id = member.guild_id.as_str();
    let days = number(sent.get("days")).filter(|days| *days != 0.0);
    let days = days.unwrap_or(USUAL_DAYS).trunc().clamp(1.0, MOST_DAYS) as i64;
    let to = now();
    let from = to - TimeDelta::days(days);

    let (zone, staff, history) = tokio::try_join!(
        reading_zone(db, guild_id, sent.get("tz")),
        staff_of(db, guild_id),
        History::read(db, guild_id, from),
    )?;
    let mut history = history;
    let first = history.messages.first();
    let window = Window {
        days,
        from: iso_date(&from),
        to: iso_date(&to),
        first_message_at: first.map(|message| iso_date(&message.created_at)),
    };
    let exempted = history.exempt(engine, guild_id).await?;

    let lang = current_lang();
    let truncated = history.is_cut;
    // Out of the way of the other requests: it can take a second.
    let work = tokio::task::spawn_blocking(move || {
        let scene = Scene {
            messages: &history.messages,
            staff: &staff,
            zone,
            days: days_until(to, days, zone),
            lang,
        };
        let found = matching::play(&tried, scene.messages);
        let before = in_service.map(|rule| matching::play(&rule, scene.messages));
        Simulation {
            window,
            timezone: zone.name(),
            scanned: scene.messages.len(),
            exempted,
            truncated,
            approximate: tried.is_approximate(),
            draft: scene.summary(&found),
            baseline: before.as_ref().map(|before| scene.summary(before)),
            diff: before.as_ref().map(|before| scene.diff(&found, before)),
            duration_ms: 0,
        }
    });
    let mut simulation = work.await.map_err(|error| {
        tracing::error!(%error, guild_id, "simulation de règle interrompue");
        Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &t("api.sim_failed"))
    })?;
    simulation.duration_ms = started_at.elapsed().as_millis() as u64;
    Ok(simulation)
}

/// Refuses who may not set the filters, or who the journals are closed to: a simulation
/// would open them.
async fn check(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let sections = Sections::of(db, member, AUTOMOD).await?;
    if member.access.can_manage_settings() {
        return Ok(());
    }
    if !sections.rights(AUTOMOD).can_configure {
        return Err(sections::admins_only());
    }
    if !sections.hides(JOURNALS) {
        return Ok(());
    }
    let why = serde_json::json!({
        "error": t("api.sim_needs_journals"),
        "code": "feature_denied",
        "featureKey": JOURNALS,
    });
    Err(Failure::Refused(StatusCode::FORBIDDEN, why))
}

/// The time zone the page is read in, else the server's.
async fn reading_zone(db: &ADb, guild_id: &str, asked: Option<&Value>) -> Result<Tz, DbErr> {
    let asked = asked.and_then(Value::as_str);
    if let Some(zone) = asked.and_then(|name| name.parse().ok()) {
        return Ok(zone);
    }
    let server = (guild::Column::Id, guild_id);
    let saved: Option<String> =
        read_column::<guild::Entity, _>(db, guild::Column::Timezone, server).await?;
    Ok(zone_of(saved.as_deref()))
}
