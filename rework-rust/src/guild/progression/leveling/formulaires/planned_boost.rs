//! `POST /dashboard/{guild_id}/leveling/gains/boosts`: a boost of XP to plan. The page
//! says why it is refused next to what was written.
use form_shared::page_form::{Sent::Words, page_form};

page_form!(
    /// The dates are those of the clock of the browser, `zone`.
    PlannedBoost,
    "xp_boost",
    &[
        ("multiplier", Words),
        ("label", Words),
        ("starts_at", Words),
        ("ends_at", Words),
        ("channel_id", Words),
        ("zone", Words),
    ],
);
