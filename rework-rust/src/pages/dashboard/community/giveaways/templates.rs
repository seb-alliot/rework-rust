//! The contests kept ready under a name, and the settings saved under one.
use chrono_tz::Tz;
use runique::prelude::serde_json::{self, Value as Json};
use runique::prelude::*;

use super::contests::channel_name;
use super::saved::{Preset, Template};
use crate::pages::dashboard::shared::{
    form_choices::Choice,
    translated_texts::{date_and_time, text_with},
};

/// What a contest may keep of the look for itself. The answers to a click and
/// the refusals stay rules of the server.
pub const LOOK: [&str; 12] = [
    "embedColorActive",
    "embedColorPending",
    "embedColorEnded",
    "embedColorValidated",
    "titleTemplate",
    "descriptionTemplate",
    "footerTemplate",
    "thumbnailUrl",
    "imageUrl",
    "joinButtonLabel",
    "joinButtonEmoji",
    "joinButtonStyle",
];

/// The prize of a template made from saved settings, which waits for a real
/// one. `giv_tpl_config_prize` in every language of the dashboard: the template
/// may have been made in one and be read in another.
pub const PRIZES_TO_SET: [&str; 2] = ["Lot à définir", "Prize to be set"];

const MINUTES_PER_HOUR: i64 = 60;
const MINUTES_PER_DAY: i64 = 24 * MINUTES_PER_HOUR;

/// A line of the list of templates. Its announcement is drawn by the script
/// when it is unfolded.
#[derive(Serialize)]
pub struct Row {
    id: String,
    name: String,
    prize: String,
    awaits_prize: bool,
    lasts: String,
    winners: String,
    /// `None`: the channel is picked when the contest is launched.
    channel: Option<String>,
    ignores_bonuses: bool,
    /// `plain`, `server` or `custom`.
    look: &'static str,
    is_from_settings: bool,
}

/// A duration in the unit it was written in.
fn lasting(minutes: i64) -> String {
    if minutes % MINUTES_PER_DAY == 0 {
        let days = (minutes / MINUTES_PER_DAY).to_string();
        text_with("e8_giveaways_duration_days", &[("days", &days)])
    } else if minutes % MINUTES_PER_HOUR == 0 {
        let hours = (minutes / MINUTES_PER_HOUR).to_string();
        text_with("e8_giveaways_duration_hours", &[("hours", &hours)])
    } else {
        text_with(
            "e8_giveaways_duration_min",
            &[("minutes", &minutes.to_string())],
        )
    }
}

/// Where a template takes its look from: nothing kept follows the server, the
/// look of the bot alone makes a plain announcement.
fn look_of(kept: &Json, of_the_bot: &Json) -> &'static str {
    let Some(kept) = kept.as_object().filter(|kept| !kept.is_empty()) else {
        return "server";
    };
    let same = |key: &&str| {
        kept.get(*key).unwrap_or(&Json::Null) == of_the_bot.get(*key).unwrap_or(&Json::Null)
    };
    if LOOK.iter().all(same) {
        "plain"
    } else {
        "custom"
    }
}

/// The templates the page reads; one the bot wrote otherwise is left out.
/// `of_the_bot`: the look the bot has without settings.
pub fn rows(templates: &[Json], channels: &[Choice], of_the_bot: &Json) -> Vec<Row> {
    templates
        .iter()
        .filter_map(|template| serde_json::from_value::<Template>(template.clone()).ok())
        .map(|template| Row {
            awaits_prize: PRIZES_TO_SET.contains(&template.prize.as_str()),
            lasts: lasting(template.duration_minutes),
            winners: text_with(
                "giv_winners_count",
                &[("count", &template.winner_count.to_string())],
            ),
            channel: template
                .channel_id
                .as_deref()
                .filter(|id| !id.is_empty())
                .map(|id| channel_name(id, channels)),
            ignores_bonuses: template.ignore_bonuses.unwrap_or(false),
            look: look_of(&template.style_overrides, of_the_bot),
            is_from_settings: template.preset_id.is_some(),
            id: template.id,
            name: template.name,
            prize: template.prize,
        })
        .collect()
}

/// A line of the saved settings.
#[derive(Serialize)]
pub struct Saved {
    id: String,
    name: String,
    saved: String,
    /// A template was made with it.
    has_template: bool,
}

pub fn saved(presets: &[Json], templates: &[Json], zone: &Tz) -> Vec<Saved> {
    presets
        .iter()
        .filter_map(|preset| serde_json::from_value::<Preset>(preset.clone()).ok())
        .map(|preset| Saved {
            saved: text_with(
                "giv_cfg_preset_saved_at",
                &[("date", &date_and_time(&preset.updated_at, zone))],
            ),
            has_template: templates
                .iter()
                .any(|template| template["presetId"].as_str() == Some(preset.id.as_str())),
            id: preset.id,
            name: preset.name,
        })
        .collect()
}
