//! `POST /api/dashboard/telemetry`: how the dashboard is used, as counters the
//! browser adds up. Nothing in them tells who it was.
mod counters;
mod entry;
mod visitors;

use runique::prelude::serde_json::Value;
use runique::translation::t;
use runique::{prelude::*, tokio::task::JoinSet};

pub use self::counters::flush;
use self::entry::Entry;
use base_auth::signed_in::SignedIn;
use base_web::{
    limits::rate_limiter,
    request::JsonBody,
    response::{Failure, json_error},
};
use guild_core::{access, user::access::is_bot_admin};

/// The most counters in one request.
const MAX_ENTRIES: usize = 300;

/// The most servers one request may speak of.
const MAX_SERVERS: usize = 10;

/// A tab sends its counters every 30 seconds: several of them fit.
static REQUESTS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(20, 60));

/// Answers 204 even when it keeps nothing: the dashboard has no error to show.
pub async fn record(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let (db, user_id) = (&engine.db, session.user_id.as_str());
    if !REQUESTS.is_allowed(user_id) {
        return Ok(json_error(
            StatusCode::TOO_MANY_REQUESTS,
            &t("api.too_many_requests"),
        ));
    }
    let mut entries: Vec<Entry> = body
        .get("entries")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(MAX_ENTRIES)
        .filter_map(Entry::read)
        .collect();
    // Bot administrators open every server to help: that isn't real usage.
    if entries.is_empty() || is_bot_admin(db, user_id).await? {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }

    // A counter only goes to a server whose dashboard the member sees.
    // Each server costs a question to Discord: a page only speaks of a few.
    let mut servers: Vec<&str> = Vec::new();
    for entry in &entries {
        let guild_id = entry.key.guild_id.as_str();
        if !servers.contains(&guild_id) && servers.len() < MAX_SERVERS {
            servers.push(guild_id);
        }
    }
    let mut opened: HashSet<String> = HashSet::new();
    let mut asked = JoinSet::new();
    for guild_id in servers {
        let guild_id = guild_id.to_string();
        if guild_id.is_empty() {
            opened.insert(guild_id);
            continue;
        }
        let (db, user_id) = (db.clone(), user_id.to_string());
        asked.spawn(async move {
            let access = access::of_member(&db, &guild_id, &user_id).await;
            matches!(access, Ok(Some(_))).then_some(guild_id)
        });
    }
    while let Some(answer) = asked.join_next().await {
        opened.extend(answer.ok().flatten());
    }
    entries.retain(|entry| opened.contains(&entry.key.guild_id));
    if !entries.is_empty() {
        let date = Utc::now().format("%Y-%m-%d").to_string();
        let visitor = visitors::hash_of(&engine, user_id, &date).await;
        counters::add(db, &date, entries, visitor.as_deref());
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}
