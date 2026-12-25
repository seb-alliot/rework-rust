//! What the messages are made of: their types, and the habits of who writes them.
use runique::prelude::*;

use crate::figures::{compact, share};
use tools::writing::translated_texts::text;

/// What the messages are made of.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Content {
    pub messages: f64,
    pub with_link: f64,
    pub with_emoji: f64,
    pub type_text: f64,
    pub type_image: f64,
    pub type_gif: f64,
    pub type_video: f64,
    pub type_sticker: f64,
    pub type_file: f64,
    pub type_voice: f64,
    pub type_poll: f64,
    pub style_reply: f64,
    pub style_mention: f64,
    pub style_thread: f64,
    pub len_long: f64,
    pub len_short: f64,
}

/// `components/admin/content_mix.html`.
#[derive(Serialize)]
pub struct Mix {
    is_empty: bool,
    types: Vec<Kind>,
    habits: Vec<Habit>,
}

#[derive(Serialize)]
struct Kind {
    label: String,
    percent: f64,
    percent_label: String,
}

#[derive(Serialize)]
struct Habit {
    label: String,
    percent_label: String,
    value_label: String,
}

impl Mix {
    pub fn of(content: &Content) -> Self {
        let mut types = [
            ("cns_type_text", content.type_text),
            ("cns_type_image", content.type_image),
            ("cns_type_gif", content.type_gif),
            ("cns_type_video", content.type_video),
            ("cns_type_sticker", content.type_sticker),
            ("cns_type_file", content.type_file),
            ("cns_type_voice", content.type_voice),
            ("cns_type_poll", content.type_poll),
        ];
        types.sort_by(|(_, one), (_, other)| other.total_cmp(one));
        let highest = types[0].1.max(1.0);
        let habits = [
            ("cns_habit_reply", content.style_reply),
            ("cns_habit_mention", content.style_mention),
            ("cns_habit_link", content.with_link),
            ("cns_habit_emoji", content.with_emoji),
            ("cns_habit_thread", content.style_thread),
            ("cns_habit_long", content.len_long),
            ("cns_habit_short", content.len_short),
        ];
        Self {
            is_empty: content.messages == 0.0,
            types: types
                .into_iter()
                .filter(|(_, count)| *count > 0.0)
                .map(|(label, count)| Kind {
                    label: text(label),
                    percent: count / highest * 100.0,
                    percent_label: share(count, content.messages, 0),
                })
                .collect(),
            habits: habits
                .into_iter()
                .map(|(label, count)| Habit {
                    label: text(label),
                    percent_label: share(count, content.messages, 0),
                    value_label: compact(count),
                })
                .collect(),
        }
    }
}
