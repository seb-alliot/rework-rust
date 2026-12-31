//! The draw itself: who wins among those who entered.
use runique::prelude::*;

use crate::draws::{
    conditions::eligibility::{present, still_allowed},
    display::look::Look,
    entries::linked_accounts::one_by_person,
};
use base_web::response::Failure;
use entities_community_life::giveaway::Model;

/// `count` winners among `candidates`, at most: those who still may win and are still
/// on the server, each with the chances of their best role.
pub(in crate::draws) async fn winners_among(
    engine: &AEngine,
    guild_id: &str,
    draw: &Model,
    look: &Look,
    mut candidates: Vec<String>,
    count: usize,
) -> Result<Vec<String>, Failure> {
    let db = &engine.db;
    // Those kept out since still take part in a draw that is over: not in a new one.
    candidates.retain(|user_id| !look.blocked.contains(user_id));
    if candidates.is_empty() {
        return Ok(candidates);
    }
    if look.folds_linked {
        candidates = one_by_person(db, guild_id, candidates).await;
    }
    let there = present(guild_id, &candidates).await.unwrap_or_else(|error| {
        // Better a draw among everyone than none because Discord didn't answer.
        tracing::error!(%error, guild_id, giveaway = %draw.id, "présence des participants non lue : tirage égalitaire");
        HashMap::new()
    });
    let mut candidates = still_allowed(db, guild_id, draw, candidates, &there).await;
    // Nobody left at all looks more like a failed read than like an empty server.
    if !there.is_empty() {
        candidates.retain(|user_id| there.contains_key(user_id));
    }

    let chances = |user_id: &str| {
        let member = there.get(user_id)?;
        let theirs = look.extra_chances.iter();
        let theirs = theirs.filter(|(role_id, _)| member.has_role(role_id));
        theirs
            .map(|(_, weight)| u64::try_from(*weight).unwrap_or(1))
            .max()
    };
    let mut pool: Vec<(u64, String)> = candidates
        .into_iter()
        .map(|user_id| (Ord::max(1, chances(&user_id).unwrap_or(1)), user_id))
        .collect();
    let mut winners = Vec::with_capacity(count);
    while winners.len() < count && !pool.is_empty() {
        let all: u64 = pool.iter().map(|(chances, _)| chances).sum();
        let mut left = below(all)?;
        let drawn = pool.iter().position(|(chances, _)| {
            let is_drawn = left < *chances;
            left = left.saturating_sub(*chances);
            is_drawn
        });
        winners.push(pool.swap_remove(drawn.unwrap_or(0)).1);
    }
    Ok(winners)
}

/// A whole number under `limit`, from the system's own source: prizes are won with it.
fn below(limit: u64) -> Result<u64, Failure> {
    let mut drawn = [0u8; 8];
    getrandom::fill(&mut drawn).map_err(|error| {
        tracing::error!(%error, "tirage de giveaway impossible");
        Failure::because(StatusCode::INTERNAL_SERVER_ERROR, "api.internal")
    })?;
    Ok(u64::from_le_bytes(drawn) % Ord::max(1, limit))
}
