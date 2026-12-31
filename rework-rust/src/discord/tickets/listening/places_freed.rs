//! A channel or a thread is gone, or a thread is archived: a ticket that waits may have its
//! place.
// Bot: ticketQueueService.ts, `onTicketCapacityFreed`.
use std::{
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::prelude::*;
use twilight_model::gateway::event::Event;

use discord_shared::{failures::Failed, module::Heard, servers::is_served_here};
use guild_tickets::cycle::opening::waiting::{self, Held};

/// Channels and threads come and go all day long, and almost no server has a queue. What is
/// missed meanwhile is found by [`try_all_again`].
const KEPT_FOR: Duration = Duration::from_secs(30);

type Known = Option<(Instant, Arc<HashSet<Held>>)>;

static HELD: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

pub async fn on_place_freed(heard: &Heard) -> Result<(), Failed> {
    let Some(guild_id) = heard.guild_id.as_deref() else {
        return Ok(());
    };
    // A category is freed by one of its channels, or by going itself.
    let categories = match &heard.event {
        Event::ChannelDelete(gone) => [Some(gone.id), gone.parent_id],
        Event::ThreadDelete(_) => [None, None],
        Event::ThreadUpdate(thread) => {
            let state = thread.thread_metadata.as_ref();
            if !state.is_some_and(|state| state.archived) {
                return Ok(());
            }
            [None, None]
        }
        _ => return Ok(()),
    };
    let held = held_lately(&heard.engine.db).await?;
    if held.is_empty() {
        return Ok(());
    }
    // The tickets of a server may live on the one of its staff: its limits count there.
    let mut freed = vec![
        format!("GUILD_CHANNELS:{guild_id}"),
        format!("ACTIVE_THREADS:{guild_id}"),
    ];
    let categories = categories.into_iter().flatten();
    freed.extend(categories.map(|id| format!("CATEGORY_CHANNELS:{id}")));
    let is_freed = |one: &&Held| {
        one.guild_id == guild_id
            || one
                .scope
                .as_ref()
                .is_some_and(|scope| freed.contains(scope))
    };
    for one in held.iter().filter(is_freed) {
        if is_served_here(&one.guild_id) {
            waiting::let_in_soon(&heard.engine, &one.guild_id);
        }
    }
    Ok(())
}

pub async fn try_all_again(engine: &AEngine) -> Result<(), Failed> {
    waiting::let_in_everywhere(engine).await;
    Ok(())
}

async fn held_lately(db: &ADb) -> Result<Arc<HashSet<Held>>, DbErr> {
    let known = || HELD.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((read_at, held)) = known().as_ref()
        && read_at.elapsed() < KEPT_FOR
    {
        return Ok(held.clone());
    }
    let held = Arc::new(waiting::held(db).await?);
    *known() = Some((Instant::now(), held.clone()));
    Ok(held)
}
