//! `POST …/start`: the sign-ups close and the seeds are set, in their order, drawn at
//! once or drawn live.
use runique::chrono::TimeDelta;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use runique::sea_orm::TransactionTrait;

use crate::{
    TournamentInPath,
    board::phases::{self, Phase},
    drafts::note,
    held::{OPEN, enter, hold, read},
    loading::{RUNNING, load},
    on_discord::{planned_event, public_page, tell_bot, tell_change},
    refused,
};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::{db::now, places::numbered};
use base_security::crypto::shuffled;
use base_web::{request::JsonBody, response::Failure};
use entities_community_life::{
    tournament::{ActiveModel, Column, Entity, Model},
    tournament_entrant as entrant,
};
use guild_core::access::Own;

/// Between the start and the first name drawn live, for the members to come.
const LEAD: TimeDelta = TimeDelta::seconds(20);

/// How the seeds are given out.
#[derive(Clone, Copy, PartialEq)]
enum Seeding {
    Order,
    Random,
    Live,
}

impl Seeding {
    fn of(sent: &Value) -> Self {
        match sent.get("seeding").and_then(Value::as_str) {
            Some("random") => Self::Random,
            Some("live") => Self::Live,
            _ => Self::Order,
        }
    }

    /// What the journal adds.
    fn told(self) -> &'static str {
        match self {
            Self::Order => "",
            Self::Random => ", têtes de série tirées au sort",
            Self::Live => ", tirage au sort en direct",
        }
    }
}

/// The time between two names: slow for a few, for many to hold in three minutes.
fn draw_step(entrants: usize) -> i32 {
    let step = 180_000.0 / Ord::max(entrants, 1) as f64;
    step.clamp(250.0, 4_000.0).round() as i32
}

/// Whether the staff picked the first matches of those who signed up.
fn is_laid_out(phases: &[Phase]) -> bool {
    let mut first = phases.iter().filter(|phase| phase.source.phase.is_none());
    first.any(|phase| phase.layout.is_some())
}

fn check(tournament: &Model, entrants: usize, seeding: Seeding) -> Result<(), Failure> {
    let has_channel = tournament
        .channel_id
        .as_deref()
        .is_some_and(|id| !id.is_empty());
    let code = if entrants < 2 {
        "tournament_not_enough_entrants"
    } else if tournament.vote_minutes != 0 && !has_channel {
        "tournament_no_vote_channel"
    } else if seeding == Seeding::Live && is_laid_out(&phases::read(&tournament.phases)) {
        "tournament_draw_with_layout"
    } else {
        return Ok(());
    };
    Err(refused(StatusCode::BAD_REQUEST, code))
}

pub async fn start(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TournamentInPath { tournament_id }): Path<TournamentInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = enter(db, &member).await?;
    let seeding = Seeding::of(&sent);
    read(db, &data_id, &tournament_id).await?;

    let transaction = db.begin().await?;
    let tournament = hold(&transaction, &data_id, &tournament_id, &OPEN).await?;
    let tournament =
        tournament.ok_or_else(|| refused(StatusCode::CONFLICT, "tournament_already_started"))?;
    let loaded = load(&transaction, &[&tournament])
        .await?
        .remove(&tournament.id);
    let entrants = loaded.map(|loaded| loaded.entrants).unwrap_or_default();
    check(&tournament, entrants.len(), seeding)?;
    let ordered: Vec<&str> = entrants.iter().map(|entrant| entrant.id.as_str()).collect();
    let ordered = if seeding == Seeding::Order {
        ordered
    } else {
        shuffled(ordered)
    };
    let seeds: Vec<(&str, i32)> = ordered.into_iter().zip(1..).collect();
    let (id, seed) = (entrant::Column::Id, entrant::Column::Seed);
    let updated_at = Some(entrant::Column::UpdatedAt);
    numbered::<entrant::Entity>(id, seed, updated_at, &seeds)
        .exec(&transaction)
        .await?;
    let is_live = seeding == Seeding::Live;
    Entity::update_many()
        .set(ActiveModel {
            status: Set(RUNNING.to_string()),
            started_at: Set(Some(now())),
            finished_at: Set(None),
            draw_starts_at: Set(is_live.then(|| now() + LEAD)),
            draw_step_ms: Set(if is_live { draw_step(seeds.len()) } else { 0 }),
            draw_message_id: Set(None),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(&tournament.id))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    planned_event::follow_aside(&engine, guild_id, &tournament.id);
    tell_change(&engine, guild_id).await;
    tell_bot(guild_id, &tournament.id);
    let event = BusinessEvent::TournamentStarted {
        tournament_id: tournament.id.clone(),
        title: tournament.title.clone(),
        participant_count: i64::try_from(entrants.len()).unwrap_or(i64::MAX),
        url: public_page(guild_id, &tournament.id),
    };
    announce(guild_id, &event);
    let details = format!("« {} »{}", tournament.title, seeding.told());
    note(&engine, &member, "Lancement d'un tournoi", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
