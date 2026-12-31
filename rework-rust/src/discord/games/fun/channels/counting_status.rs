//! Where the count stands, posted again at the bottom of its channel once nobody has
//! counted for a while. A restart forgets it, until the next number.
// Bot: countingStatsService.ts, `scheduleCountingStatus`.
use std::sync::Mutex;

use runique::{prelude::*, tokio::task::AbortHandle, translation::Lang};

use super::played::Played;
use crate::scores::counting::{best_of, moment};
use base_bot::presence;
use base_discord::{
    Refusal,
    requests::messages::{self, Embed, Message},
    server_content::{
        channels::to_write_in,
        server::{self, Server},
    },
};
use base_locks::LockAnyway;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::SUCCESS,
    server::servers,
};
use entities_community_life::{
    fun_counting_player::Model as Player,
    fun_game_state::{ActiveModel, Column, Entity, Model},
};
use guild_core::language::spoken_on;

const QUIET_FOR: Duration = Duration::from_secs(10 * 60);
const SEGMENTS: i32 = 12;
const MEDALS: [&str; 3] = ["🥇", "🥈", "🥉"];

/// The number waited after, and what waits, by server.
static WAITS: LazyLock<Mutex<HashMap<String, (String, AbortHandle)>>> =
    LazyLock::new(Mutex::default);

/// Starts the wait again: somebody has just counted.
pub fn wait_again(played: &Played<'_>) {
    let (engine, guild_id) = (played.engine.clone(), played.guild_id.to_string());
    let (channel_id, message_id) = (played.channel_id.clone(), played.message_id.clone());
    // Held until the wait is written down: it can't end before.
    let mut waits = WAITS.lock_anyway();
    let wait = tokio::spawn({
        let (guild_id, message_id) = (guild_id.clone(), message_id.clone());
        async move {
            tokio::time::sleep(QUIET_FOR).await;
            // From here on, another number no longer stops it.
            if !is_last(&guild_id, &message_id) {
                return;
            }
            if let Err(failure) = post(&engine, &guild_id, &channel_id).await {
                tracing::error!(%failure, guild_id, "état du comptage non publié");
            }
        }
    });
    if let Some((_, former)) = waits.insert(guild_id, (message_id, wait.abort_handle())) {
        former.abort();
    }
}

fn is_last(guild_id: &str, message_id: &str) -> bool {
    let mut waits = WAITS.lock_anyway();
    let is_last = waits
        .get(guild_id)
        .is_some_and(|(last, _)| last == message_id);
    if is_last {
        waits.remove(guild_id);
    }
    is_last
}

/// The server may have turned the games off since.
async fn post(engine: &AEngine, guild_id: &str, channel_id: &str) -> Result<(), Failed> {
    let is_ours = !presence::is_blocked() && servers::is_served_here(guild_id);
    if !is_ours || !servers::ran_lately(engine, guild_id, "fun").await? {
        return Ok(());
    }
    let channel = to_write_in(guild_id, channel_id).await;
    if channel.map_err(Refusal::from)?.is_none() {
        return Ok(());
    }
    let db = &engine.db;
    let server = server::server(guild_id).await.map_err(Refusal::from)?;
    let Some(server) = server.as_ref() else {
        return Ok(());
    };
    let (state, best, lang) = tokio::join!(
        guild_fun::games(db, guild_id),
        best_of(db, guild_id, MEDALS.len() as u64),
        spoken_on(db, guild_id),
    );
    let state = state?;
    if let Some(former) = &state.counting_status_message_id
        && let Err(error) = messages::remove(channel_id, former, "").await
    {
        tracing::debug!(%error, guild_id, "ancien état du comptage non supprimé");
    }
    let drawn = drawn(server, &state, &best?, lang);
    let posted = messages::post_or_why(channel_id, &Message::embed(drawn)).await?;
    Entity::update_many()
        .set(ActiveModel {
            counting_status_message_id: Set(Some(posted)),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(guild_id))
        .exec(db)
        .await?;
    Ok(())
}

fn drawn(server: &Server, state: &Model, best: &[Player], lang: Lang) -> Embed {
    let (current, record) = (state.counting_current, state.counting_record);
    let milestone = (current / 100 + 1) * 100;
    let told = |name: &str, values: &[(&str, i32)]| {
        let values: Vec<(&str, String)> = values
            .iter()
            .map(|(key, value)| (*key, value.to_string()))
            .collect();
        let values: Vec<(&str, &str)> = values
            .iter()
            .map(|(key, value)| (*key, value.as_str()))
            .collect();
        said_with(lang, name, &values)
    };
    let next = [("milestone", milestone), ("remaining", milestone - current)];
    let mut lines = vec![
        format!(
            "## 🔢 {}",
            told("counting_status_current", &[("current", current)])
        ),
        format!(
            "### 🏆 {}",
            told("counting_status_record", &[("record", record)])
        ),
        String::new(),
        format!("⏭️ {}", told("counting_status_next", &next)),
    ];
    if !best.is_empty() {
        lines.push(String::new());
        lines.push(format!("🏆 **{}**", said(lang, "counting_status_top")));
        lines.extend(best.iter().zip(MEDALS).map(|(player, medal)| {
            let points = told("counting_points", &[("score", player.score)]);
            format!("{medal} <@{}> **{points}**", player.user_id)
        }));
    }
    if record > 0 {
        lines.push(String::new());
        lines.push(bar(current, record));
    }
    let last = state.counting_last_user_id.as_ref();
    let last = last.map_or_else(|| "-".to_string(), |id| format!("<@{id}>"));
    let updated = moment(state.counting_updated_at, lang);
    Embed {
        title: said(lang, "counting_status_title"),
        description: Some(lines.join("\n")),
        color: SUCCESS,
        fields: vec![
            (said(lang, "counting_status_last_counter"), last, true),
            (said(lang, "counting_status_last_update"), updated, true),
        ],
        footer: Some(format!(
            "{} | {}",
            server.name,
            said(lang, "counting_status_footer")
        )),
        ..Embed::default()
    }
}

/// How far the count is from its record.
fn bar(current: i32, record: i32) -> String {
    let part = f64::from(current) / f64::from(record) * f64::from(SEGMENTS);
    let full = (part.round() as i32).clamp(0, SEGMENTS) as usize;
    let empty = SEGMENTS as usize - full;
    let (full, empty) = ("█".repeat(full), "░".repeat(empty));
    format!("`{full}{empty}` **{current}/{record}**")
}
