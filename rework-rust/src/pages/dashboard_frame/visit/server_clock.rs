//! The clock of the server the member opens.
use runique::prelude::{AEngine, Utc};

use super::member_visit::Visit;
use base::common::web::response::Failure;
use tools::writing::clock::Clock;

/// Now, in the time zone of the server.
pub async fn clock_of(engine: &AEngine, visit: &Visit) -> Result<Clock, Failure> {
    Ok(Clock {
        zone: visit.timezone(engine).await?,
        now: Utc::now(),
    })
}
