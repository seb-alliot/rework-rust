//! What a click makes on Discord for a module: a role, channels. One at a time for
//! each server, and not again right after, as `channelProvisioningService.ts`.
use std::{
    collections::HashSet,
    sync::{LazyLock, Mutex, PoisonError},
};

use runique::prelude::{
    AEngine, Deserialize, RateLimiter, Serialize, StatusCode, Utc, tokio, tracing,
};
use runique::translation::{current_lang, t, with_lang};

use super::access::InGuild;
use base_cache::shared_with_bot::{keep, kept_as};
use base_web::{limits::rate_limiter, response::Failure};

/// Between two of them that make something.
const PAUSE_SECONDS: u32 = 10 * 60;

static UNDER_WAY: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

/// What costs most, per minute: each may make channels or dozens of roles.
static IN_A_ROW: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(10, 60));

/// Refuses a member who asks for too many of them on the server.
pub fn check_not_in_a_row(member: &InGuild) -> Result<(), Failure> {
    let key = format!("{}:{}", member.session.user_id, member.guild_id);
    if IN_A_ROW.is_allowed(&key) {
        Ok(())
    } else {
        let why = t("api.too_many_writes_in_a_row");
        Err(Failure::refused(StatusCode::TOO_MANY_REQUESTS, &why))
    }
}

/// Held while Discord is asked; let go when dropped.
pub struct UnderWay(String);

impl UnderWay {
    /// `None` when the same is already being made.
    pub fn start(key: &str) -> Option<Self> {
        let mut under_way = UNDER_WAY.lock().unwrap_or_else(PoisonError::into_inner);
        under_way
            .insert(key.to_string())
            .then(|| Self(key.to_string()))
    }
}

impl Drop for UnderWay {
    fn drop(&mut self) {
        let mut under_way = UNDER_WAY.lock().unwrap_or_else(PoisonError::into_inner);
        under_way.remove(&self.0);
    }
}

/// Runs `work` to its end, even when the page is closed meanwhile: what is half made on
/// Discord would stay there with nothing to name it.
pub async fn to_the_end<T: Send + 'static>(
    work: impl Future<Output = Result<T, Failure>> + Send + 'static,
) -> Result<T, Failure> {
    let done = tokio::spawn(with_lang(current_lang(), work)).await;
    done.unwrap_or_else(|error| {
        tracing::error!(%error, "travail sur Discord interrompu");
        let why = t("api.raid_work_broken");
        Err(Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why))
    })
}

/// Who made it last, and until when it isn't made again. The bot reads the same.
#[derive(Deserialize, Serialize)]
pub struct Pause {
    /// In milliseconds.
    until: f64,
    pub by: String,
}

impl Pause {
    /// The minutes left, one at the least.
    pub fn minutes(&self) -> u32 {
        (self.seconds() / 60.0).ceil().max(1.0) as u32
    }

    fn seconds(&self) -> f64 {
        ((self.until - Utc::now().timestamp_millis() as f64) / 1000.0).ceil()
    }

    /// The one still running for `key`.
    pub async fn running(engine: &AEngine, key: &str) -> Option<Self> {
        let pause: Self = kept_as(engine, &kept_under(key)).await?;
        (pause.seconds() > 0.0).then_some(pause)
    }

    pub async fn start(engine: &AEngine, key: &str, by: &str) {
        let pause = Self {
            until: Utc::now().timestamp_millis() as f64 + f64::from(PAUSE_SECONDS) * 1000.0,
            by: by.to_string(),
        };
        keep(engine, &kept_under(key), &pause, u64::from(PAUSE_SECONDS)).await;
    }
}

/// Outside `guild:{id}:`, which every write of the dashboard empties.
fn kept_under(key: &str) -> String {
    format!("provision:cooldown:{key}")
}
