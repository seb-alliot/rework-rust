//! Who has the roles of the menus, however they got or lost them: a click, a hand, another
//! bot, a departure. The numbers on the buttons follow.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::{HashMap, HashSet, LazyLock};
use twilight_model::{
    gateway::event::Event,
    id::{Id, marker::RoleMarker},
};

use super::count_refreshes::refresh_soon;
use discord_shared::{failures::Failed, module::Heard};
use guild_reaction_roles::counts::menus_to_recount;

type Roles = HashSet<Id<RoleMarker>>;

/// Beyond, all are forgotten: each is learnt again at their next change.
const MOST_MEMBERS: usize = 50_000;

/// The roles of the members as last heard, by server and member. Discord tells the new ones
/// only, and tells them too for a new nickname or avatar.
static HEARD: LazyLock<Mutex<HashMap<(u64, u64), Roles>>> = LazyLock::new(Mutex::default);

fn heard_roles() -> MutexGuard<'static, HashMap<(u64, u64), Roles>> {
    HEARD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the member had before; `None` when nothing was heard of them yet.
fn remember(member: (u64, u64), roles: Roles) -> Option<Roles> {
    let mut heard = heard_roles();
    if heard.len() >= MOST_MEMBERS && !heard.contains_key(&member) {
        heard.clear();
    }
    heard.insert(member, roles)
}

pub async fn follow_changes(heard: &Heard) -> Result<(), Failed> {
    let Event::MemberUpdate(update) = &heard.event else {
        return Ok(());
    };
    let roles: Roles = update.roles.iter().copied().collect();
    let member = (update.guild_id.get(), update.user.id.get());
    let changed = remember(member, roles.clone())
        .map(|before| before.symmetric_difference(&roles).copied().collect());
    recount_for(heard, changed).await
}

pub async fn follow_departure(heard: &Heard) -> Result<(), Failed> {
    let Event::MemberRemove(gone) = &heard.event else {
        return Ok(());
    };
    let member = (gone.guild_id.get(), gone.user.id.get());
    let had = heard_roles().remove(&member);
    recount_for(heard, had).await
}

/// `changed`: the roles given or lost; `None` when they aren't known, and every menu of the
/// server that shows numbers is then written again.
async fn recount_for(heard: &Heard, changed: Option<Roles>) -> Result<(), Failed> {
    let Some(guild_id) = &heard.guild_id else {
        return Ok(());
    };
    if changed.as_ref().is_some_and(HashSet::is_empty) {
        return Ok(());
    }
    let changed: Option<HashSet<String>> =
        changed.map(|roles| roles.iter().map(Id::to_string).collect());
    let engine = &heard.engine;
    let menus = menus_to_recount(&engine.db, guild_id, changed.as_ref()).await?;
    refresh_soon(engine, guild_id, menus);
    Ok(())
}
