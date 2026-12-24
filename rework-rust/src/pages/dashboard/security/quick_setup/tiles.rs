//! What is on at once: the tiles of the protections.
use runique::prelude::{
    serde_json::{Map, Value},
    *,
};

use super::levels::levels;
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// The switches a level counts: `AUTOMOD_FILTER_TOTAL`.
const SWITCHES: usize = 12;

#[derive(Serialize)]
pub(super) struct Setup {
    cards: Vec<Card>,
    /// The tiles of « Custom », when no level is saved.
    custom: Option<Tiles>,
    /// The filters, set one by one.
    detail: String,
}

#[derive(Serialize)]
struct Card {
    id: &'static str,
    icon: &'static str,
    name: String,
    description: String,
    is_recommended: bool,
    is_active: bool,
    tiles: Tiles,
}

#[derive(Serialize)]
struct Tiles {
    filters: String,
    spam: String,
    sanction: String,
    raid: String,
}

pub(super) fn setup_of(
    filters: &Map<String, Value>,
    raid: &Map<String, Value>,
    detail: String,
) -> Setup {
    let holds = |level: &Value, saved: &Map<String, Value>| {
        level.as_object().is_some_and(|level| {
            level
                .iter()
                .all(|(key, value)| saved.get(key) == Some(value))
        })
    };
    let levels = levels();
    let active = levels
        .iter()
        .position(|level| holds(&level.filters, filters) && holds(&level.raid, raid));
    let cards = levels
        .iter()
        .enumerate()
        .map(|(index, level)| Card {
            id: level.id,
            icon: level.icon,
            name: text(&format!("am_preset_{}_name", level.id)),
            description: text(&format!("am_preset_{}_desc", level.id)),
            is_recommended: level.is_recommended,
            is_active: active == Some(index),
            tiles: tiles(
                level.filters.as_object().unwrap_or(&Map::new()),
                level.raid.as_object().unwrap_or(&Map::new()),
            ),
        })
        .collect();
    Setup {
        cards,
        custom: active.is_none().then(|| tiles(filters, raid)),
        detail,
    }
}

fn tiles(filters: &Map<String, Value>, raid: &Map<String, Value>) -> Tiles {
    let is_on =
        |values: &Map<String, Value>, key: &str| values.get(key) == Some(&Value::Bool(true));
    let number = |values: &Map<String, Value>, key: &str| {
        values
            .get(key)
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .to_string()
    };
    let on = [
        "spamEnabled",
        "linksEnabled",
        "capsEnabled",
        "emojisEnabled",
        "mentionsEnabled",
        "ghostPingEnabled",
        "antiEveryoneEnabled",
        "profanityEnabled",
        "inviteFilterEnabled",
    ]
    .iter()
    .filter(|key| is_on(filters, key))
    .count()
        + [
            "antiRaidEnabled",
            "scamFilterEnabled",
            "scamImageFilterEnabled",
        ]
        .iter()
        .filter(|key| is_on(raid, key))
        .count();
    let off = || text("am_presets_tile_off");
    let spam_on = is_on(filters, "spamEnabled");
    let action = filters
        .get("spamAction")
        .and_then(Value::as_str)
        .unwrap_or_default();
    Tiles {
        filters: format!("{on} / {SWITCHES}"),
        spam: if spam_on {
            format!(
                "{} / {} s",
                number(filters, "spamLimit"),
                number(filters, "spamIntervalSeconds")
            )
        } else {
            off()
        },
        sanction: match (spam_on, action) {
            (false, _) => off(),
            (true, "WARN") => text("am_presets_sanction_warn"),
            (true, "TIMEOUT") => text("am_presets_sanction_timeout"),
            (true, other) => other.to_string(),
        },
        raid: if is_on(raid, "antiRaidEnabled") {
            text_with(
                "am_presets_tile_joins",
                &[
                    ("count", &number(raid, "antiRaidJoinThreshold")),
                    ("seconds", &number(raid, "antiRaidJoinWindowSec")),
                ],
            )
        } else {
            off()
        },
    }
}
