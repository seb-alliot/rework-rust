//! The three highlights, each leading to its view.
use runique::prelude::*;

use crate::drawing::parts::share_of;
use crate::{
    answers::{Activity, Content, TrendDay},
    drawing::chart_card::written_number,
    tools::filters::Settings,
};
use pages_core::dashboard::shared::writing::translated_texts::{
    decimal, percent, short_day, text, text_with,
};

/// The kinds of message, apart from text, and their names.
const TYPES: [(&str, &str); 7] = [
    ("typeImage", "anx_type_image"),
    ("typeGif", "anx_type_gif"),
    ("typeLink", "anx_type_link"),
    ("typeVideo", "anx_type_video"),
    ("typeSticker", "anx_type_sticker"),
    ("typeForward", "anx_type_forward"),
    ("typeVoice", "anx_type_voice"),
];

#[derive(Serialize)]
pub(super) struct Highlight {
    label: String,
    title: String,
    image: Option<String>,
    description: Option<String>,
    cta: String,
    pub(super) href: String,
}

/// The highest day of a daily measure, and that day.
pub(super) fn peak_of(days: &[TrendDay], read: fn(&TrendDay) -> f64) -> (f64, Option<String>) {
    days.iter().fold((0.0, None), |(best, day), trend| {
        let value = read(trend);
        if value > best {
            (value, Some(short_day(&trend.date_key)))
        } else {
            (best, day)
        }
    })
}

pub(super) fn highlights(
    activity: &Activity,
    content: Option<&Content>,
    settings: &Settings,
) -> Vec<Highlight> {
    let top_channel = activity.top_channels.first();
    let channel = Highlight {
        label: text("anx_highlight_channel"),
        title: top_channel.map_or_else(
            || "–".to_string(),
            |channel| format!("#{}", channel.name.as_deref().unwrap_or("?")),
        ),
        image: None,
        description: top_channel.map(|channel| {
            text_with(
                "anx_highlight_channel_desc",
                &[
                    ("count", &written_number(channel.messages)),
                    (
                        "share",
                        &percent(share_of(channel.messages, activity.kpis.messages.value), 1),
                    ),
                ],
            )
        }),
        cta: text("anx_highlight_channel_cta"),
        href: settings.href("channels", &[]),
    };
    let top_emoji = content.and_then(|content| content.emojis.first());
    let emoji = Highlight {
        label: text("anx_highlight_emoji"),
        title: match top_emoji {
            Some(emoji) if emoji.image_url.is_some() => {
                format!(":{}:", emoji.name.as_deref().unwrap_or("?"))
            }
            Some(emoji) => emoji.key.clone(),
            None => "–".to_string(),
        },
        image: top_emoji.and_then(|emoji| emoji.image_url.clone()),
        description: top_emoji.map(|emoji| {
            text_with(
                "anx_highlight_emoji_desc",
                &[("count", &written_number(emoji.count))],
            )
        }),
        cta: text("anx_highlight_content_cta"),
        href: settings.href("emojis", &[]),
    };
    let rising = content.and_then(rising_type);
    let shows_change = settings.compare && rising.as_ref().is_some_and(|rising| rising.2.is_some());
    let kind = Highlight {
        label: text(if shows_change {
            "anx_highlight_type_rising"
        } else {
            "anx_highlight_type_top"
        }),
        title: rising
            .as_ref()
            .map_or_else(|| "–".to_string(), |rising| rising.0.clone()),
        image: None,
        description: rising.map(|(_, share, delta)| {
            let mut said = text_with("anx_highlight_type_desc", &[("share", &percent(share, 1))]);
            if let Some(delta) = delta.filter(|_| settings.compare) {
                let sign = if delta >= 0.0 { "+" } else { "−" };
                let points = text_with(
                    "anx_unit_points",
                    &[("value", &decimal((delta.abs() * 10.0).round() / 10.0, 1))],
                );
                said.push_str(&format!(", {sign}{points}"));
            }
            said
        }),
        cta: text("anx_highlight_content_cta"),
        href: settings.href("content", &[]),
    };
    vec![channel, emoji, kind]
}

/// The kind of message, apart from text, whose share grew most: its name, its
/// share and how much it moved.
fn rising_type(content: &Content) -> Option<(String, f64, Option<f64>)> {
    let totals = &content.totals;
    let messages = totals.get("messages").copied().unwrap_or_default();
    if messages <= 0.0 {
        return None;
    }
    let previous = content
        .previous
        .as_ref()
        .filter(|previous| previous.get("messages").copied().unwrap_or_default() > 0.0);
    let mut best: Option<(String, f64, Option<f64>)> = None;
    for (key, label) in TYPES {
        let share = share_of(totals.get(key).copied().unwrap_or_default(), messages);
        let delta = previous.map(|previous| {
            let before = previous.get("messages").copied().unwrap_or_default();
            share - share_of(previous.get(key).copied().unwrap_or_default(), before)
        });
        let score = delta.unwrap_or(share);
        let beaten = best
            .as_ref()
            .is_none_or(|(_, share, delta)| score > delta.unwrap_or(*share));
        if beaten {
            best = Some((text(label), share, delta));
        }
    }
    best
}
