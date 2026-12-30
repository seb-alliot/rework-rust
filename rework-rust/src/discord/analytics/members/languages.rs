//! The language each member has Discord in, on their profile. It comes with all they ask of
//! the bot: only a change is written.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::{prelude::*, sea_orm::Condition};

use crate::{ANALYTICS, consent};
use base_database::db::now;
use discord_shared::owner;
use entities_servers::member_profile::{ActiveModel, Column, Entity};
use guild_core::network::data_server;

const MOST_KEPT: usize = 50_000;

#[derive(Default)]
struct Known {
    /// By server and member.
    languages: HashMap<(u64, u64), String>,
    /// The TypeScript bot may have written others in between.
    times_taken: u32,
}

static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

fn known() -> MutexGuard<'static, Known> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

pub async fn note(
    engine: &AEngine,
    guild_id: &str,
    member: (u64, u64),
    language: &str,
) -> Result<(), DbErr> {
    if !consent::is_given(engine, guild_id).await || !is_new(member, language) {
        return Ok(());
    }
    let written = write(engine, guild_id, member.1, language).await;
    if written.is_err() {
        // To be tried again the next time.
        known().languages.remove(&member);
    }
    written
}

/// Keeps it on the way: a second click at once writes nothing.
fn is_new(member: (u64, u64), language: &str) -> bool {
    let times_taken = owner::times_taken(ANALYTICS);
    let mut known = known();
    if known.times_taken != times_taken || known.languages.len() > MOST_KEPT {
        known.languages.clear();
        known.times_taken = times_taken;
    }
    if known
        .languages
        .get(&member)
        .is_some_and(|kept| kept == language)
    {
        return false;
    }
    known.languages.insert(member, language.to_string());
    true
}

async fn write(engine: &AEngine, guild_id: &str, member: u64, language: &str) -> Result<(), DbErr> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    Entity::update_many()
        .set(ActiveModel {
            locale: Set(Some(language.to_string())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(member.to_string()))
        .filter(
            Condition::any()
                .add(Column::Locale.is_null())
                .add(Column::Locale.ne(language)),
        )
        .exec(db)
        .await?;
    Ok(())
}
