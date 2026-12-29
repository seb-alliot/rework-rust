//! How far a server went, from adding the bot to paying: each step in
//! `acquisition_events`, the sum of them in `guild_lifecycles`.
mod server_progress;
mod step;

use std::sync::{Mutex, PoisonError};

use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, utils::aliases::ADb};

use base_database::db::now;
use base_scheduling::background::run_in_background;
use base_security::signed_links::signature;
use base_settings::text;
use entities_measures::{acquisition_event, guild_lifecycle};
use server_progress::advance;
pub use step::{Bought, Payment, Step};

/// Signs the accounts written in the journal, never by their identifier: one could be
/// found again from a plain digest.
static ACCOUNTS_SECRET: LazyLock<Option<String>> = LazyLock::new(|| {
    let secret = text("ANALYTICS_HASH_SECRET").map(|secret| secret.trim().to_string());
    if secret.is_none() {
        tracing::warn!("ANALYTICS_HASH_SECRET absente : étapes sans compte rattaché");
    }
    secret
});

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
    record_aside(db, guild_id, None, steps);
}

/// [`reached`], for steps taken by the account `user_id`.
pub fn reached_by(db: &ADb, guild_id: &str, user_id: &str, steps: Vec<Step>) {
    let actor = ACCOUNTS_SECRET.as_deref();
    let actor = actor.map(|secret| signature(secret, user_id));
    record_aside(db, guild_id, actor, steps);
}

fn record_aside(db: &ADb, guild_id: &str, actor: Option<String>, steps: Vec<Step>) {
    let (db, guild_id) = (db.clone(), guild_id.to_string());
    run_in_background("étape du serveur", async move {
        record(&db, &guild_id, actor, steps).await
    });
}

/// Writes the steps and how far they take the server, whose line is held meanwhile:
/// its steps are added to those it has.
async fn record(
    db: &ADb,
    guild_id: &str,
    actor: Option<String>,
    mut steps: Vec<Step>,
) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    let read = || {
        guild_lifecycle::Entity::find_by_id(guild_id)
            .lock_exclusive()
            .one(&transaction)
    };
    let mut known = if steps.iter().any(Step::moves) {
        read().await?
    } else {
        None
    };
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
        .zip(steps)
        .map(|(place, step)| {
            let start = step.happened_at().unwrap_or(first);
            (start + runique::chrono::Duration::milliseconds(place), step)
        })
        .collect();
    let events = steps
        .iter()
        .map(|(at, step)| {
            let (name, metadata) = step.told();
            // Which place brings the servers that pay.
            let origin = known.as_ref().filter(|_| matches!(step, Step::Paid(_)));
            acquisition_event::ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                step: Set(name.to_string()),
                guild_id: Set(Some(guild_id.to_string())),
                actor_hash: Set(actor.clone()),
                source: Set(origin.and_then(|known| known.source.clone())),
                content: Set(origin.and_then(|known| known.content.clone())),
                campaign: Set(origin.and_then(|known| known.campaign.clone())),
                metadata: Set(metadata),
                occurred_at: Set(*at),
                ..Default::default()
            }
        })
        .collect::<Vec<_>>();
    acquisition_event::Entity::insert_many(events)
        .exec_without_returning(&transaction)
        .await?;

    if !steps.iter().any(|(_, step)| step.moves()) {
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
        guild_id: runique::sea_orm::ActiveValue::Unchanged(known.guild_id.clone()),
        ..Default::default()
    };
    for (at, step) in steps {
        advance(&mut known, &mut row, step, at);
    }
    row.update(&transaction).await?;
    transaction.commit().await
}
