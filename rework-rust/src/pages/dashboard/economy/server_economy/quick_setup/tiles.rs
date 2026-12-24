//! What is on at once, as tiles.
use runique::{prelude::*, translation::current_lang};

use super::paces::{PRESETS, Pace};
use crate::answer::Config;
use pages_core::dashboard::shared::writing::translated_texts::{number, text, text_with};

#[derive(Serialize)]
pub(super) struct Setup {
    is_on: bool,
    cards: Vec<Card>,
    /// The tiles of « Custom », when no pace is saved.
    custom: Option<Tiles>,
    /// The economy, where « Custom » leads.
    detail: String,
    currency_note: Option<String>,
}

#[derive(Serialize)]
struct Card {
    id: &'static str,
    icon: &'static str,
    name: String,
    description: String,
    is_recommended: bool,
    /// What is saved now.
    is_active: bool,
    tiles: Tiles,
}

#[derive(Serialize)]
struct Tiles {
    daily: String,
    cooldown: String,
    per_day: String,
    energy: String,
    adventure: String,
    work: String,
}

pub(super) fn setup_of(config: &Config, economy: &str) -> Setup {
    let saved = Pace::of(config);
    let active = PRESETS.iter().find(|(.., values)| *values == saved);
    let cards = PRESETS
        .iter()
        .map(|&(id, icon, is_recommended, values)| Card {
            id,
            icon,
            name: text(&format!("eco_preset_{id}_name")),
            description: text(&format!("eco_preset_{id}_desc")),
            is_recommended,
            is_active: values == saved,
            tiles: tiles(&values),
        })
        .collect();
    Setup {
        is_on: config.enabled,
        cards,
        custom: active.is_none().then(|| tiles(&saved)),
        detail: economy.to_string(),
        currency_note: (!config.currency_name.is_empty()).then(|| {
            text_with(
                "eco_presets_currency_note",
                &[("currency", &config.currency_name)],
            )
        }),
    }
}

fn tiles(pace: &Pace) -> Tiles {
    Tiles {
        daily: format!("{} – {}", pace.daily_reward_min, pace.daily_reward_max),
        cooldown: format!("{} h", pace.daily_cooldown_hour),
        per_day: format!("≈ {}", number(pace.daily_coins())),
        energy: format!(
            "{} · {}",
            pace.max_energy,
            text_with(
                "eco_presets_energy_refill",
                &[("hours", &pace.refill_hours().to_string())]
            )
        ),
        adventure: text_with(
            "eco_presets_adventure",
            &[("minutes", &pace.adventure_cooldown_min.to_string())],
        ),
        work: text_with(
            "eco_presets_work",
            &[
                ("min", &pace.work_reward_min.to_string()),
                ("max", &pace.work_reward_max.to_string()),
                ("every", &short_duration(pace.work_cooldown_min)),
            ],
        ),
    }
}

/// `1 h 30 min`, as `formatDuration` writes it with `Intl`'s short units.
fn short_duration(minutes: i64) -> String {
    if minutes <= 0 {
        return String::new();
    }
    let is_french = current_lang().code() == "fr";
    let (days, hours, rest) = (minutes / 1440, minutes % 1440 / 60, minutes % 60);
    let mut parts = Vec::new();
    if days > 0 {
        parts.push(match (is_french, days) {
            (true, _) => format!("{days} j"),
            (false, 1) => "1 day".to_string(),
            (false, _) => format!("{days} days"),
        });
    }
    if hours > 0 {
        parts.push(if is_french {
            format!("{hours} h")
        } else {
            format!("{hours} hr")
        });
    }
    if rest > 0 {
        parts.push(format!("{rest} min"));
    }
    parts.join(" ")
}
