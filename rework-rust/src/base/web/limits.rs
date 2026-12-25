//! How often something may be done.
use runique::prelude::{Duration, RateLimiter};

/// At most `max` times in `seconds`, for each key.
pub fn rate_limiter(max: u32, seconds: u64) -> RateLimiter {
    let limiter = RateLimiter::new().max_requests(max).retry_after(seconds);
    limiter.spawn_cleanup(Duration::from_secs(seconds));
    limiter
}
