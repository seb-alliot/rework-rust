//! The roles a member receives.
use runique::prelude::{AEngine, HashSet};
use twilight_model::gateway::payload::incoming::MemberUpdate;

use super::known::Known;
use crate::{
    consent,
    waiting::{Moment, count},
};
use base_redis::member_directory;

pub async fn follow(
    engine: &AEngine,
    guild_id: &str,
    guild: u64,
    update: &MemberUpdate,
    before: Option<&Known>,
) {
    let moment = Moment::now();
    if update.roles.is_empty() {
        return;
    }
    let had: Option<HashSet<u64>> = match before {
        Some(before) => Some(before.roles.iter().copied().collect()),
        None => written_down(engine, guild_id, &update.user.id.to_string()).await,
    };
    // Nobody knows which ones are new.
    let Some(had) = had else {
        return;
    };
    let roles = update.roles.iter().map(|id| id.get());
    let received: Vec<u64> = roles.filter(|role| !had.contains(role)).collect();
    if received.is_empty() || !consent::is_counted(engine, guild_id).await {
        return;
    }
    let member = update.user.id.get();
    count(engine, |waiting| {
        for role in received {
            waiting.add_role(guild, member, role, moment);
        }
    });
}

/// Those the TypeScript bot wrote in Redis. It hears of the same change: when it was
/// faster, nothing is new.
async fn written_down(engine: &AEngine, guild_id: &str, member_id: &str) -> Option<HashSet<u64>> {
    let mut found = member_directory::members(engine, guild_id, &[member_id]).await;
    let member = found.remove(member_id).filter(|member| member.on_server)?;
    let roles = member.roles.iter().filter_map(|id| id.parse().ok());
    Some(roles.collect())
}
