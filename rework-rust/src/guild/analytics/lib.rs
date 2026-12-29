//! `/api/dashboard/guilds/{guild_id}/analytics`: what the readers of the
//! statistics keep there. The views they saved, the notes they put on the
//! curves, the alerts and the reports they asked for, and the questions the
//! free plan counts.
//!
//! Of the statistics themselves, those the database holds are answered here,
//! with the names Discord gives. The ones that need every member at once, with
//! their roles, their tag or their status, stay with the bot, which holds them
//! in memory.
pub mod activity;
pub mod advanced;
pub mod channels;
pub mod conversation;
mod entering;
pub mod formulaires;
pub mod headcount;
pub mod kept;
pub mod period_summary;
pub mod predictions;
pub mod pulse;
pub mod reading;
mod remembered_channels;
mod routes;
mod shown_identities;
pub mod tagged_servers;
pub mod team;
pub mod written_report;

use runique::prelude::{serde_json::Value, *};

use base_cache::shared_with_bot::{keep_text, kept_text};
use base_discord::server_content::server::{self, Server};
use base_web::response::{Failure, json_text, written};
use entering::{
    ANALYTICS, Asked, enter, enter_paid_analysis, enter_to_configure, enter_to_read,
    enter_to_write, is_on_free_plan, paid_plan_only,
};
use shown_identities::{AVATAR_SIZE, identities_of, identities_still_there};

pub use routes::routes;

/// What a reading gives. Without Discord it lacks some names: it is served as
/// it is, but not kept.
struct Found {
    text: String,
    is_whole: bool,
}

/// What was read, written as the JSON text sent and kept.
fn to_keep(value: &impl Serialize) -> Result<Found, Failure> {
    kept_if(value, true)
}

fn kept_if(value: &impl Serialize, is_whole: bool) -> Result<Found, Failure> {
    Ok(Found {
        text: written(value)?,
        is_whole,
    })
}

/// What is kept under `cache_key`, else what `read` finds, then kept for
/// `seconds` (the bot's `cache.wrap`, under the same keys).
///
/// `read` is boxed before anything is awaited: these futures are heavy, and
/// the one of the route would hold it whole.
fn kept_or_read(
    engine: &AEngine,
    cache_key: &str,
    seconds: u64,
    read: impl Future<Output = Result<Found, Failure>>,
) -> impl Future<Output = Result<Response, Failure>> {
    let read = Box::pin(read);
    async move {
        if let Some(kept) = kept_text(engine, cache_key).await {
            return Ok(json_text(kept));
        }
        let found = read.await?;
        if found.is_whole {
            keep_text(engine, cache_key, &found.text, seconds).await;
        }
        Ok(json_text(found.text))
    }
}

/// The share of `whole` that `part` is, in percent with one decimal; `None`
/// of nothing.
fn share(part: i64, whole: i64) -> Option<f64> {
    (whole > 0).then(|| rounded(part as f64 / whole as f64 * 1000.0) / 10.0)
}

/// The middle value, between the two of the middle for an even count; `None`
/// without any.
fn median(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    let upper = *values.get(middle)?;
    if values.len() % 2 == 1 {
        return Some(upper);
    }
    Some((values[middle - 1] + upper) / 2.0)
}

/// The points a small curve has at most.
const CURVE_POINTS: usize = 30;

/// A long curve brought back to thirty points, by adding up packs of days.
fn small_curve(values: &[i64]) -> Vec<i64> {
    let pack = values.len().div_ceil(CURVE_POINTS).max(1);
    values.chunks(pack).map(|days| days.iter().sum()).collect()
}

/// The server as Discord shows it, for the names of its channels and the
/// threads opened in them, and whether Discord answered. When it doesn't, the
/// statistics are given without those names, as the bot does.
async fn discord_server(guild_id: &str) -> (Arc<Option<Server>>, bool) {
    match server::server(guild_id).await {
        Ok(server) => (server, true),
        Err(_) => (Arc::new(None), false),
    }
}

/// A Discord identifier, 17 to 20 digits; `None` for anything else.
fn discord_id(sent: Option<&Value>) -> Option<String> {
    let id = sent?.as_str()?;
    let has_the_form =
        (17..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
    has_the_form.then(|| id.to_string())
}

/// The first `most` Discord identifiers of a list, each once.
fn discord_ids(sent: Option<&Value>, most: usize) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for one in sent.and_then(Value::as_array).into_iter().flatten() {
        if let Some(id) = discord_id(Some(one))
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    ids.truncate(most);
    ids
}

/// The whole number nearest to `number`, a half going up as in JavaScript.
fn rounded(number: f64) -> f64 {
    (number + 0.5).floor()
}
