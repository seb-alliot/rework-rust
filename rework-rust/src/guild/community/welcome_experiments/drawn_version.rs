//! The version of the welcome a newcomer gets (`assignWelcomeVariant` and `pickVariant` of
//! the TypeScript bot). Who comes back must get the same one, whichever bot drew it first:
//! the draw is the same to the last bit.
use runique::prelude::*;

use super::{
    RUNNING, assignment, experiment,
    versions::{self, Version},
};
use base_database::db::now;

/// The version for `user_id`, written once; `None` when no test runs. A test that fails
/// never holds the welcome back.
pub async fn version_for(db: &ADb, guild_id: &str, user_id: &str) -> Option<Version> {
    match drawn_and_written(db, guild_id, user_id).await {
        Ok(version) => version,
        Err(error) => {
            tracing::warn!(%error, guild_id, user_id, "version d'accueil non attribuée");
            None
        }
    }
}

async fn drawn_and_written(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
) -> Result<Option<Version>, DbErr> {
    let running = search!(experiment::Entity => GuildId eq guild_id, Status eq RUNNING)
        .first(db)
        .await?;
    let Some(running) = running else {
        return Ok(None);
    };
    // What can't be compared any more counts as no test.
    let Ok(versions) = versions::read(Some(&running.variants)) else {
        return Ok(None);
    };
    let Some(version) = drawn(&running.id, user_id, versions) else {
        return Ok(None);
    };
    // Who comes back keeps their first line.
    assignment::Entity::insert(assignment::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        experiment_id: Set(running.id),
        guild_id: Set(guild_id.to_string()),
        user_id: Set(user_id.to_string()),
        variant_key: Set(version.key.to_string()),
        assigned_at: Set(now()),
    })
    .on_conflict_do_nothing_on([assignment::Column::ExperimentId, assignment::Column::UserId])
    .exec_without_returning(db)
    .await?;
    Ok(Some(version))
}

/// The digest of the test and the member, put on the scale of the weights.
fn drawn(experiment_id: &str, user_id: &str, mut versions: Vec<Version>) -> Option<Version> {
    const WHOLE: f64 = 4_294_967_296.0;

    let total: i64 = versions.iter().map(|version| version.weight).sum();
    let digest = first_word_of_sha1(format!("{experiment_id}:{user_id}").as_bytes());
    let place = f64::from(digest) / WHOLE * total as f64;
    let mut reached = 0;
    let chosen = versions.iter().position(|version| {
        reached += version.weight;
        place < reached as f64
    });
    match chosen {
        Some(chosen) => Some(versions.swap_remove(chosen)),
        None => versions.pop(),
    }
}

/// The first four bytes of the SHA-1 of `bytes`, as a number. No crate of the project gives
/// this digest; nothing secret rests on it here.
fn first_word_of_sha1(bytes: &[u8]) -> u32 {
    const BLOCK: usize = 64;

    let mut padded = bytes.to_vec();
    padded.push(0x80);
    while padded.len() % BLOCK != BLOCK - 8 {
        padded.push(0);
    }
    padded.extend_from_slice(&(bytes.len() as u64 * 8).to_be_bytes());

    let mut state: [u32; 5] = [
        0x6745_2301,
        0xefcd_ab89,
        0x98ba_dcfe,
        0x1032_5476,
        0xc3d2_e1f0,
    ];
    for block in padded.as_chunks::<BLOCK>().0 {
        let mut words = [0_u32; 80];
        for (word, part) in words.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = part
                .iter()
                .fold(0, |word, byte| (word << 8) | u32::from(*byte));
        }
        for at in 16..words.len() {
            let mixed = words[at - 3] ^ words[at - 8] ^ words[at - 14] ^ words[at - 16];
            words[at] = mixed.rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = state;
        for (round, word) in words.iter().enumerate() {
            let (mixed, constant) = match round {
                0..20 => ((b & c) | (!b & d), 0x5a82_7999),
                20..40 => (b ^ c ^ d, 0x6ed9_eba1),
                40..60 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdc),
                _ => (b ^ c ^ d, 0xca62_c1d6),
            };
            let next = a
                .rotate_left(5)
                .wrapping_add(mixed)
                .wrapping_add(e)
                .wrapping_add(constant)
                .wrapping_add(*word);
            (a, b, c, d, e) = (next, a, b.rotate_left(30), c, d);
        }
        for (kept, added) in state.iter_mut().zip([a, b, c, d, e]) {
            *kept = kept.wrapping_add(added);
        }
    }
    state[0]
}
