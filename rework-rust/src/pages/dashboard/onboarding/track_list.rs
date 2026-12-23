//! What a member may set up, in the order it is offered: each track opens the steps
//! that name it (`step_list.rs`).
use runique::prelude::*;

pub struct Track {
    pub key: &'static str,
    pub group: &'static str,
    pub icon: &'static str,
    minutes: u32,
    /// Picked at first on a new server, then on one already in place.
    is_usual: (bool, bool),
}

/// The keys of their texts end with these.
pub const GROUPS: [&str; 3] = ["foundation", "life", "control"];

pub static TRACKS: [Track; 11] = [
    track("structure", "foundation", "layout-grid", 2, (true, true)),
    track("moderation", "foundation", "shield", 1, (true, true)),
    track("logs", "foundation", "scroll", 1, (false, false)),
    track("greeting", "life", "door-open", 1, (true, true)),
    // A server already in place wrote its own.
    track("rules", "life", "book-open", 2, (true, false)),
    track("tickets", "life", "inbox", 1, (false, false)),
    track("levels", "life", "crown", 2, (false, false)),
    track("economy", "life", "coins", 3, (false, false)),
    track("animation", "life", "sparkles", 3, (false, false)),
    track("staff", "control", "users", 1, (false, false)),
    track("mcp", "control", "command", 1, (false, false)),
];

const fn track(
    key: &'static str,
    group: &'static str,
    icon: &'static str,
    minutes: u32,
    is_usual: (bool, bool),
) -> Track {
    Track {
        key,
        group,
        icon,
        minutes,
        is_usual,
    }
}

/// A track, for `wizard.js`.
#[derive(Serialize)]
pub struct TrackChoice {
    key: &'static str,
    minutes: u32,
    /// The servers it is picked for at first.
    usual: Vec<&'static str>,
}

pub fn choices() -> Vec<TrackChoice> {
    TRACKS
        .iter()
        .map(|track| {
            let (for_new, for_existing) = track.is_usual;
            let kinds = [("new", for_new), ("existing", for_existing)];
            TrackChoice {
                key: track.key,
                minutes: track.minutes,
                usual: kinds
                    .into_iter()
                    .filter(|(_, is_usual)| *is_usual)
                    .map(|(kind, _)| kind)
                    .collect(),
            }
        })
        .collect()
}
