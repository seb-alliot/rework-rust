//! How far a server went, from adding the bot to paying: each step in
//! `acquisition_events`, the sum of them in `guild_lifecycles`.
use std::sync::{Mutex, PoisonError};

use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::TransactionTrait;

use base_database::db::now;
use base_scheduling::background::run_in_background;
use base_writing::format::{iso_date, strings_in};
use entities_measures::{acquisition_event, guild_lifecycle};

pub enum Step {
    DashboardOpened,
    SetupStarted {
        step: String,
    },
    SetupAdvanced {
        step: String,
        from: Option<String>,
    },
    SetupBack {
        step: String,
        from: Option<String>,
    },
    SetupCompleted {
        reason: &'static str,
        server_kind: Option<String>,
        tracks: Vec<String>,
    },
    GiftRedeemed {
        plan: &'static str,
        months: u32,
        reason: String,
    },
}

impl Step {
    /// The end of the setup, with what its `state` tells of the server: the
    /// kind of community, and what it came for.
    pub fn completed(reason: &'static str, state: &serde_json::Value) -> Self {
        Self::SetupCompleted {
            reason,
            server_kind: state["kind"].as_str().map(str::to_string),
            tracks: strings_in(&state["tracks"]).map(str::to_string).collect(),
        }
    }

    /// Its name in the journal, and what is said of it.
    fn told(&self) -> (&'static str, Option<serde_json::Value>) {
        match self {
            Self::DashboardOpened => ("dashboard_first_open", None),
            Self::SetupStarted { step } => (
                "onboarding_started",
                Some(serde_json::json!({ "step": step })),
            ),
            Self::SetupAdvanced { step, from } => (
                "onboarding_step",
                Some(serde_json::json!({ "step": step, "from": from })),
            ),
            Self::SetupBack { step, from } => (
                "onboarding_back",
                Some(serde_json::json!({ "step": step, "from": from })),
            ),
            Self::SetupCompleted {
                reason,
                server_kind,
                tracks,
            } => (
                "onboarding_completed",
                Some(serde_json::json!({
                    "reason": reason,
                    "serverKind": server_kind,
                    "tracks": tracks,
                })),
            ),
            Self::GiftRedeemed {
                plan,
                months,
                reason,
            } => (
                "gift_redeemed",
                Some(serde_json::json!({ "plan": plan, "months": months, "reason": reason })),
            ),
        }
    }
}

/// The servers whose dashboard is known to be open: every page asks again.
static OPENED: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

/// Someone came to use the bot: many servers add it and forget it.
pub fn record_first_opening(db: &ADb, guild_id: &str) {
    let new = OPENED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(guild_id.to_string());
    if new {
        reached(db, guild_id, vec![Step::DashboardOpened]);
    }
}

/// Records the steps the server reached, in order.
pub fn reached(db: &ADb, guild_id: &str, steps: Vec<Step>) {
    let (db, guild_id) = (db.clone(), guild_id.to_string());
    run_in_background("étape du serveur", async move {
        record(&db, &guild_id, steps).await
    });
}

/// Writes the steps and how far they take the server, whose line is held meanwhile:
/// its steps are added to those it has.
async fn record(db: &ADb, guild_id: &str, mut steps: Vec<Step>) -> Result<(), DbErr> {
    // Going back changes nothing to how far the server went.
    let moves = |steps: &[Step]| {
        steps
            .iter()
            .any(|step| !matches!(step, Step::SetupBack { .. }))
    };
    let transaction = db.begin().await?;
    let read = || {
        guild_lifecycle::Entity::find_by_id(guild_id)
            .lock_exclusive()
            .one(&transaction)
    };
    let mut known = if moves(&steps) { read().await? } else { None };
    // The set of servers already seen empties at each start: a first opening is
    // only one when the database knows none.
    let is_opened = known
        .as_ref()
        .is_some_and(|known| known.dashboard_first_opened_at.is_some());
    steps.retain(|step| !(is_opened && matches!(step, Step::DashboardOpened)));
    if steps.is_empty() {
        return Ok(());
    }

    // The bot lists the steps by date: two of them never have the same.
    let first = now();
    let steps: Vec<(NaiveDateTime, Step)> = (0..)
        .map(|place| first + chrono::Duration::milliseconds(place))
        .zip(steps)
        .collect();
    let events = steps
        .iter()
        .map(|(at, step)| {
            let (name, metadata) = step.told();
            acquisition_event::ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                step: Set(name.to_string()),
                guild_id: Set(Some(guild_id.to_string())),
                metadata: Set(metadata),
                occurred_at: Set(*at),
                ..Default::default()
            }
        })
        .collect::<Vec<_>>();
    acquisition_event::Entity::insert_many(events)
        .exec_without_returning(&transaction)
        .await?;

    if steps
        .iter()
        .all(|(_, step)| matches!(step, Step::SetupBack { .. }))
    {
        return transaction.commit().await;
    }
    if known.is_none() {
        guild_lifecycle::Entity::insert_many([guild_lifecycle::ActiveModel {
            guild_id: Set(guild_id.to_string()),
            updated_at: Set(first),
            ..Default::default()
        }])
        .on_conflict_do_nothing()
        .exec_without_returning(&transaction)
        .await?;
        known = read().await?;
    }
    let Some(mut known) = known else {
        return transaction.commit().await;
    };
    let mut row = guild_lifecycle::ActiveModel {
        guild_id: sea_orm::ActiveValue::Unchanged(known.guild_id.clone()),
        ..Default::default()
    };
    for (at, step) in steps {
        advance(&mut known, &mut row, step, at);
    }
    row.update(&transaction).await?;
    transaction.commit().await
}

/// What `step`, reached at `now`, changes to the line `known` of the server: `row`
/// has it to write. A first time is never overwritten.
fn advance(
    known: &mut guild_lifecycle::Model,
    row: &mut guild_lifecycle::ActiveModel,
    step: Step,
    now: NaiveDateTime,
) {
    match step {
        Step::DashboardOpened => {
            known.dashboard_first_opened_at.get_or_insert(now);
            row.dashboard_first_opened_at = Set(known.dashboard_first_opened_at);
        }
        Step::SetupStarted { .. } => {
            known.onboarding_started_at.get_or_insert(now);
            row.onboarding_started_at = Set(known.onboarding_started_at);
        }
        Step::SetupAdvanced { step, .. } => {
            let mut seen = match known.onboarding_steps.take() {
                Some(serde_json::Value::Object(seen)) => seen,
                _ => serde_json::Map::new(),
            };
            seen.entry(step.clone())
                .or_insert_with(|| iso_date(&now).into());
            known.onboarding_steps = Some(seen.into());
            row.onboarding_steps = Set(known.onboarding_steps.clone());
            row.onboarding_last_step = Set(Some(step));
            known.onboarding_started_at.get_or_insert(now);
            row.onboarding_started_at = Set(known.onboarding_started_at);
        }
        Step::SetupCompleted {
            server_kind,
            tracks,
            ..
        } => {
            known.onboarding_completed_at.get_or_insert(now);
            row.onboarding_completed_at = Set(known.onboarding_completed_at);
            let seconds = known
                .onboarding_started_at
                .map(|start| (now - start).num_seconds().max(0))
                .and_then(|seconds| seconds.try_into().ok());
            known.onboarding_seconds = known.onboarding_seconds.or(seconds);
            row.onboarding_seconds = Set(known.onboarding_seconds);
            if server_kind.is_some() {
                row.server_kind = Set(server_kind);
            }
            row.tracks = Set(Some(tracks));
        }
        Step::GiftRedeemed { .. } => {
            let origin = known.activation_origin.take();
            known.activation_origin = origin
                .filter(|origin| !origin.is_empty())
                .or_else(|| Some("GIFT".to_string()));
            row.activation_origin = Set(known.activation_origin.clone());
        }
        Step::SetupBack { .. } => {}
    }
}
