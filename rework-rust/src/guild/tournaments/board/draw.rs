//! The live draw: the order is drawn at once when the tournament starts, then
//! shown name after name. All of it follows from the time.
use runique::chrono::NaiveDateTime;
use runique::prelude::Serialize;

use super::Entrant;
use base_writing::format::iso_date;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Draw {
    starts_at: String,
    step_ms: i32,
    total: usize,
    /// The names already out: the seeds from 1 to this one.
    pub revealed: usize,
}

/// Where the draw stands; `None` without one, or once it is over. The last
/// name stays shown one step.
pub fn state(
    starts_at: Option<NaiveDateTime>,
    step_ms: i32,
    total: usize,
    now: NaiveDateTime,
) -> Option<Draw> {
    let starts_at = starts_at.filter(|_| step_ms > 0)?;
    let steps = (now - starts_at)
        .num_milliseconds()
        .div_euclid(i64::from(step_ms));
    // Below zero before the first name.
    let revealed = usize::try_from(steps).unwrap_or(0);
    (revealed <= total).then(|| Draw {
        starts_at: iso_date(&starts_at),
        step_ms,
        total,
        revealed,
    })
}

/// Hides the names not out yet: they don't leave the server.
pub fn hide_undrawn_names(entrants: Vec<Entrant>, revealed: usize) -> Vec<Entrant> {
    let hidden = |entrant: Entrant| Entrant {
        id: format!("?draw-{}", entrant.seed).into(),
        name: "?".into(),
        seed: entrant.seed,
        placeholder: true,
        withdrawn: false,
    };
    entrants
        .into_iter()
        .enumerate()
        .map(|(at, entrant)| {
            if at < revealed {
                entrant
            } else {
                hidden(entrant)
            }
        })
        .collect()
}
