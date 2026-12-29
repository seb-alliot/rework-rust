//! The time zones a server or a member may choose.
use runique::chrono_tz::{TZ_VARIANTS, Tz};
use runique::prelude::{LazyLock, serde_json::Value};

/// The one of a server that chose none.
pub const DEFAULT: &str = "Europe/Paris";

/// The other names are old ones, such as `US/Pacific`: still accepted, they
/// aren't offered.
const REGIONS: [&str; 11] = [
    "Africa/",
    "America/",
    "Antarctica/",
    "Arctic/",
    "Asia/",
    "Atlantic/",
    "Australia/",
    "Etc/GMT",
    "Europe/",
    "Indian/",
    "Pacific/",
];

static OFFERED: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    let mut names: Vec<&str> = TZ_VARIANTS
        .iter()
        .map(|zone| zone.name())
        .filter(|name| *name == "UTC" || REGIONS.iter().any(|region| name.starts_with(region)))
        .collect();
    names.sort_unstable();
    names
});

/// The time zone's name, nothing for one that doesn't exist.
pub fn known(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|name| exists(name))
        .map(str::to_string)
}

/// The time zone `saved`, the default one when it no longer exists.
pub fn current(saved: &str) -> &str {
    if exists(saved) { saved } else { DEFAULT }
}

/// The time zone `saved` of a server, the default one without any that exists.
pub fn zone_of(saved: Option<&str>) -> Tz {
    saved
        .and_then(|name| name.parse().ok())
        .unwrap_or(Tz::Europe__Paris)
}

/// The time zones to pick from. A list without the `current` one would look as
/// if none was chosen.
pub fn time_zone_choices(current: &str) -> Vec<&str> {
    let mut available = OFFERED.clone();
    if let Err(place) = available.binary_search(&current) {
        available.insert(place, current);
    }
    available
}

fn exists(name: &str) -> bool {
    name.parse::<Tz>().is_ok()
}
