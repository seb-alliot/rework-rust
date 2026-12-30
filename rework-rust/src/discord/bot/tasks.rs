//! What the modules do at set times. The TypeScript bot leaves a task alone once its
//! module is taken over.
use runique::chrono::TimeDelta;
use runique::{
    prelude::*,
    tokio::{
        select,
        sync::watch,
        task::{AbortHandle, JoinSet},
        time::sleep,
    },
};

use super::{modules::MODULES, under_way};
use base_bot::presence;
use base_scheduling::cron::occurrences;
use discord_shared::{module::Task, owner};

/// The tasks of a same minute start within this time, not all at once.
const SPREAD_SECONDS: u32 = 30;

struct Planned {
    module: &'static str,
    task: &'static Task,
    last_run: Option<AbortHandle>,
}

/// Starts each task at its times, until the bot stops.
pub async fn run_on_time(engine: AEngine, mut stopped: watch::Receiver<bool>) {
    let mut planned: Vec<Planned> = MODULES
        .iter()
        .flat_map(|module| {
            let tasks = module.tasks.iter();
            tasks.filter_map(move |task| {
                Some(Planned {
                    module: module.shared_as()?,
                    task,
                    last_run: None,
                })
            })
        })
        .collect();
    if planned.is_empty() {
        return;
    }
    let mut under_way = JoinSet::new();
    loop {
        let minute = select! {
            minute = next_minute() => minute,
            _ = stopped.changed() => break,
        };
        under_way::forget_ended(&mut under_way);
        for Planned {
            module,
            task,
            last_run,
        } in &mut planned
        {
            // A run still going when its time comes again isn't doubled.
            let is_under_way = last_run.as_ref().is_some_and(|run| !run.is_finished());
            if is_under_way || occurrences(task.times, minute, minute, 1).is_empty() {
                continue;
            }
            let run = run_unless_stopped(engine.clone(), module, task, stopped.clone());
            *last_run = Some(under_way.spawn(run));
        }
    }
    under_way::finish(&mut under_way, "tâches planifiées").await;
}

/// Waits for the clock to reach the next minute, which it gives.
async fn next_minute() -> NaiveDateTime {
    let now = Utc::now();
    let into_the_minute = TimeDelta::seconds(now.timestamp().rem_euclid(60))
        + TimeDelta::nanoseconds(i64::from(now.timestamp_subsec_nanos()));
    let next = now - into_the_minute + TimeDelta::minutes(1);
    // The clock may have been set back meanwhile: the same minute would come twice.
    while let Ok(left) = (next - Utc::now()).to_std()
        && !left.is_zero()
    {
        sleep(left).await;
    }
    next.naive_utc()
}

async fn run_unless_stopped(
    engine: AEngine,
    module: &'static str,
    task: &'static Task,
    mut stopped: watch::Receiver<bool>,
) {
    select! {
        () = sleep(starts_after(task.name)) => {}
        _ = stopped.changed() => return,
    }
    // Asked again at the last moment, as the TypeScript bot does.
    let may_run = !presence::is_blocked() || runs_while_blocked(task.name);
    if !may_run || !owner::is_ours(&engine, None, Some(module)).await {
        return;
    }
    if let Err(failure) = (task.run)(&engine).await {
        tracing::error!(task = task.name, %failure, "tâche planifiée en échec");
    }
}

/// What is too old is erased whether the bot is let to serve or not
/// (`isJobAllowedWhileBlocked`).
fn runs_while_blocked(name: &str) -> bool {
    name.ends_with("-prune")
}

/// The same second for the same name, as in the TypeScript bot (`startOffsetMs`).
fn starts_after(name: &str) -> Duration {
    let sum = name.bytes().fold(0_u32, |sum, byte| {
        sum.wrapping_mul(31).wrapping_add(u32::from(byte))
    });
    Duration::from_secs(u64::from(sum % SPREAD_SECONDS))
}
