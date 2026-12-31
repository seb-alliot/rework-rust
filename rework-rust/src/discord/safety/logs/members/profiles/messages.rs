//! How many messages each member wrote. Their profile is written twice a minute at the
//! most: until then, the messages are counted in memory.
use std::{
    mem,
    sync::{Mutex, MutexGuard},
    time::Instant,
};

use runique::prelude::{serde_json::json, *};
use twilight_model::channel::Message;

use super::{ActiveModel, Added, of_member, save, tell_counted};

use base_database::db::now;
use base_discord::server_content::server::Member;
use base_locks::LockAnyway;
use discord_shared::messages::described::AsDescribed;
use entities_servers::member_profile::{Column, Entity};
use guild_core::network::data_server;

const PERIOD: Duration = Duration::from_secs(30);

/// A server and a member.
type Key = (u64, u64);

#[derive(Default)]
struct Waiting {
    counts: HashMap<Key, i32>,
    written_at: HashMap<Key, Instant>,
}

static WAITING: LazyLock<Mutex<Waiting>> = LazyLock::new(Mutex::default);

fn waiting() -> MutexGuard<'static, Waiting> {
    WAITING.lock_anyway()
}

pub async fn note(db: &ADb, guild: u64, message: &Message) {
    let key = (guild, message.author.id.get());
    let Some(count) = due(key) else {
        return;
    };
    let guild_id = guild.to_string();
    let Some(writer) = writer(message) else {
        return;
    };
    let row = ActiveModel {
        // Who writes there is there: their return may have gone unseen.
        guild_left_at: Set(None),
        last_message_at: Set(Some(now())),
        last_message_channel_id: Set(Some(message.channel_id.to_string())),
        ..of_member(&guild_id, &writer)
    };
    let added = Added {
        messages: count,
        ..Added::default()
    };
    if let Err(error) = save(db, &guild_id, row, added).await {
        tracing::warn!(%error, guild, member = key.1, "activité du membre non enregistrée");
        *waiting().counts.entry(key).or_default() += count;
    }
}

/// Counts the message; gives how many to write when it is time to.
fn due(key: Key) -> Option<i32> {
    let mut waiting = waiting();
    let count = waiting.counts.entry(key).or_default();
    *count += 1;
    let last = waiting.written_at.get(&key);
    if last.is_some_and(|last| last.elapsed() < PERIOD) {
        return None;
    }
    waiting.written_at.insert(key, Instant::now());
    waiting.counts.remove(&key)
}

fn writer(message: &Message) -> Option<Member> {
    let member = message.member.as_ref();
    json!({
        "nick": member.and_then(|member| member.nick.as_ref()),
        "avatar": member.and_then(|member| member.avatar.as_ref()),
        "roles": [],
        "user": &message.author,
    })
    .as_described()
}

/// Writes what still waits. Who has no profile yet isn't counted; who left meanwhile stays
/// gone.
pub async fn write_waiting(db: &ADb) {
    let counts = {
        let mut waiting = waiting();
        let counts = mem::take(&mut waiting.counts);
        waiting.written_at.retain(|_, at| at.elapsed() < PERIOD);
        let written = counts.keys().map(|key| (*key, Instant::now()));
        waiting.written_at.extend(written);
        counts
    };
    for ((guild, user), count) in counts {
        if let Err(error) = add(db, guild, user, count).await {
            tracing::warn!(%error, guild, member = user, "messages du membre non comptés");
            *waiting().counts.entry((guild, user)).or_default() += count;
        }
    }
}

async fn add(db: &ADb, guild: u64, user: u64, count: i32) -> Result<(), DbErr> {
    let (guild_id, user_id) = (guild.to_string(), user.to_string());
    let data_id = data_server(db, &guild_id).await;
    let more = {
        use sea_query::ExprTrait;

        Expr::col(Column::MessageCount).add(count)
    };
    let saved = Entity::update_many()
        .col_expr(Column::MessageCount, more)
        .col_expr(Column::LastSeenAt, Expr::value(now()))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(user_id.as_str()))
        .exec_with_returning(db)
        .await?;
    let added = Added {
        messages: count,
        ..Added::default()
    };
    if let Some(saved) = saved.first() {
        tell_counted(&guild_id, &user_id, added, saved.message_count, 0);
    }
    Ok(())
}
