//! What fills the site by itself.
use runique::prelude::{Serialize, serde_json::Value};

use crate::saved::{CatalogChannel, CatalogRole};
use guild_community_site::formulaires::{
    MOST_ANNOUNCED_CHANNELS, USUAL_HOUR, USUAL_SHORTEST, USUAL_TAG, USUAL_WEEKDAY, tag_of,
};
use pages_core::dashboard::shared::writing::translated_texts::text;

/// The days of the weekly summary, Sunday first as the bot counts them.
const WEEKDAYS: [&str; 7] = [
    "ste_auto_day_0",
    "ste_auto_day_1",
    "ste_auto_day_2",
    "ste_auto_day_3",
    "ste_auto_day_4",
    "ste_auto_day_5",
    "ste_auto_day_6",
];

/// What fills the site by itself.
#[derive(Serialize)]
pub(super) struct Auto {
    announcements: bool,
    pub(super) channels: Vec<Picked>,
    tag: String,
    shortest: i64,
    module_pages: bool,
    weekly: bool,
    weekdays: Vec<Number>,
    hours: Vec<Number>,
}

#[derive(Serialize)]
pub(super) struct Picked {
    id: String,
    pub(super) name: String,
    /// Empty for the colour of the text.
    color: String,
    is_picked: bool,
    /// No longer in the server: sent back as it is.
    is_gone: bool,
}

#[derive(Serialize)]
struct Number {
    value: i64,
    label: String,
    is_picked: bool,
}

/// The roles of the server, those of `picked` checked; one of them the server
/// no longer has is kept.
pub(super) fn roles(listed: &[CatalogRole], picked: &[String]) -> Vec<Picked> {
    let known = listed.iter().map(|role| Picked {
        id: role.id.clone(),
        name: role.name.clone(),
        color: if role.color == "#000000" {
            String::new()
        } else {
            role.color.clone()
        },
        is_picked: picked.contains(&role.id),
        is_gone: false,
    });
    let gone = picked
        .iter()
        .filter(|id| !listed.iter().any(|role| role.id == **id))
        .map(|id| Picked {
            id: id.clone(),
            name: String::new(),
            color: String::new(),
            is_picked: true,
            is_gone: true,
        });
    known.chain(gone).collect()
}

/// The channels the bot can write in, `picked` selected; kept when the bot can
/// no longer write there.
pub(super) fn announce_channels(listed: &[CatalogChannel], picked: Option<&String>) -> Vec<Picked> {
    let picked = picked.map(String::as_str).unwrap_or_default();
    let mut channels: Vec<Picked> = listed
        .iter()
        .filter(|channel| channel.bot_can_send)
        .map(|channel| Picked {
            id: channel.id.clone(),
            name: channel.name.clone(),
            color: String::new(),
            is_picked: channel.id == picked,
            is_gone: false,
        })
        .collect();
    if !picked.is_empty() && !channels.iter().any(|channel| channel.is_picked) {
        channels.push(Picked {
            id: picked.to_string(),
            name: String::new(),
            color: String::new(),
            is_picked: true,
            is_gone: true,
        });
    }
    channels
}

/// The automatic site as saved, read as the bot's `normalizeSiteAuto` does.
pub(super) fn auto(saved: &Value, channels: &[CatalogChannel]) -> Auto {
    let part = |name: &str| saved.get(name).unwrap_or(&Value::Null);
    let (announcements, weekly) = (part("announcements"), part("weeklySummary"));
    let is_on = |part: &Value| part.get("enabled") == Some(&Value::Bool(true));
    let within = |value: Option<&Value>, least: i64, most: i64, usual: i64| {
        let number = value.and_then(|value| match value {
            // An empty text counts as zero, as `Number("")` does for the bot.
            Value::String(written) if written.trim().is_empty() => Some(0.0),
            Value::String(written) => written.trim().parse::<f64>().ok(),
            other => other.as_f64(),
        });
        number
            .filter(|number| number.is_finite())
            .map_or(usual, |number| (number.round() as i64).clamp(least, most))
    };
    let mut picked: Vec<&str> = Vec::new();
    for id in announcements
        .get("channelIds")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        let is_id = (17..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
        if is_id && !picked.contains(&id) && picked.len() < MOST_ANNOUNCED_CHANNELS {
            picked.push(id);
        }
    }
    let tag = announcements
        .get("tag")
        .and_then(Value::as_str)
        .map(tag_of)
        .filter(|tag| !tag.is_empty())
        .unwrap_or_else(|| USUAL_TAG.to_string());
    let weekday = within(weekly.get("weekday"), 0, 6, USUAL_WEEKDAY);
    let hour = within(weekly.get("hour"), 0, 23, USUAL_HOUR);
    let mut listed: Vec<Picked> = channels
        .iter()
        .map(|channel| Picked {
            id: channel.id.clone(),
            name: channel.name.clone(),
            color: String::new(),
            is_picked: picked.contains(&channel.id.as_str()),
            is_gone: false,
        })
        .collect();
    let gone: Vec<Picked> = picked
        .iter()
        .filter(|id| !channels.iter().any(|channel| channel.id == **id))
        .map(|id| Picked {
            id: (*id).to_string(),
            name: String::new(),
            color: String::new(),
            is_picked: true,
            is_gone: true,
        })
        .collect();
    listed.extend(gone);
    Auto {
        announcements: is_on(announcements),
        channels: listed,
        tag,
        shortest: within(announcements.get("minLength"), 0, 2000, USUAL_SHORTEST),
        module_pages: is_on(part("modulePages")),
        weekly: is_on(weekly),
        weekdays: WEEKDAYS
            .iter()
            .zip(0..)
            .map(|(label, value)| Number {
                value,
                label: text(label),
                is_picked: value == weekday,
            })
            .collect(),
        hours: (0..24)
            .map(|value| Number {
                value,
                label: format!("{value:02} h"),
                is_picked: value == hour,
            })
            .collect(),
    }
}
