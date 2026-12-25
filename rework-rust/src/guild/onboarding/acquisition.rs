//! How far a server went, from adding the bot to paying: each step in
//! `acquisition_events`, the sum of them in `guild_lifecycles`.
use std::sync::{Mutex, PoisonError};

use runique::{prelude::*, utils::aliases::ADb};

use base::common::{
    database::db::now,
    scheduling::background::run_in_background,
    writing::format::{iso_date, strings_in},
};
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
        for step in steps {
            record(&db, &guild_id, step).await?;
        }
        Ok::<_, DbErr>(())
    });
}

async fn record(db: &ADb, guild_id: &str, step: Step) -> Result<(), DbErr> {
    let now = now();
    // The set of servers already seen empties at each start: a first opening is
    // only one when the database knows none.
    if matches!(step, Step::DashboardOpened) {
        let known = guild_lifecycle::Entity::find_by_id(guild_id.to_string())
            .one(db)
            .await?;
        if known.is_some_and(|known| known.dashboard_first_opened_at.is_some()) {
            return Ok(());
        }
    }
    let (name, metadata) = match &step {
        Step::DashboardOpened => ("dashboard_first_open", None),
        Step::SetupStarted { step } => (
            "onboarding_started",
            Some(serde_json::json!({ "step": step })),
        ),
        Step::SetupAdvanced { step, from } => (
            "onboarding_step",
            Some(serde_json::json!({ "step": step, "from": from })),
        ),
        Step::SetupBack { step, from } => (
            "onboarding_back",
            Some(serde_json::json!({ "step": step, "from": from })),
        ),
        Step::SetupCompleted {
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
        Step::GiftRedeemed {
            plan,
            months,
            reason,
        } => (
            "gift_redeemed",
            Some(serde_json::json!({ "plan": plan, "months": months, "reason": reason })),
        ),
    };
    acquisition_event::ActiveModel {
        step: Set(name.to_string()),
        guild_id: Set(Some(guild_id.to_string())),
        metadata: Set(metadata),
        occurred_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await?;

    // Going back changes nothing to how far the server went.
    if matches!(step, Step::SetupBack { .. }) {
        return Ok(());
    }
    guild_lifecycle::Entity::insert_many([guild_lifecycle::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        updated_at: Set(now),
        ..Default::default()
    }])
    .on_conflict_do_nothing()
    .exec_without_returning(db)
    .await?;
    let Some(known) = guild_lifecycle::Entity::find_by_id(guild_id.to_string())
        .one(db)
        .await?
    else {
        return Ok(());
    };

    // A first time is never overwritten.
    let first_setup = known.onboarding_started_at.or(Some(now));
    let mut row = guild_lifecycle::ActiveModel {
        guild_id: sea_orm::ActiveValue::Unchanged(known.guild_id),
        ..Default::default()
    };
    match step {
        Step::DashboardOpened => {
            row.dashboard_first_opened_at = Set(known.dashboard_first_opened_at.or(Some(now)));
        }
        Step::SetupStarted { .. } => row.onboarding_started_at = Set(first_setup),
        Step::SetupAdvanced { step, .. } => {
            let mut seen = match known.onboarding_steps {
                Some(serde_json::Value::Object(seen)) => seen,
                _ => serde_json::Map::new(),
            };
            seen.entry(step.clone())
                .or_insert_with(|| iso_date(&now).into());
            row.onboarding_steps = Set(Some(seen.into()));
            row.onboarding_last_step = Set(Some(step));
            row.onboarding_started_at = Set(first_setup);
        }
        Step::SetupCompleted {
            server_kind,
            tracks,
            ..
        } => {
            row.onboarding_completed_at = Set(known.onboarding_completed_at.or(Some(now)));
            let seconds = known
                .onboarding_started_at
                .map(|start| (now - start).num_seconds().max(0))
                .and_then(|seconds| seconds.try_into().ok());
            row.onboarding_seconds = Set(known.onboarding_seconds.or(seconds));
            if server_kind.is_some() {
                row.server_kind = Set(server_kind);
            }
            row.tracks = Set(Some(tracks));
        }
        Step::GiftRedeemed { .. } => {
            let origin = known.activation_origin.filter(|origin| !origin.is_empty());
            row.activation_origin = Set(origin.or_else(|| Some("GIFT".to_string())));
        }
        Step::SetupBack { .. } => return Ok(()),
    }
    row.update(db).await?;
    Ok(())
}
