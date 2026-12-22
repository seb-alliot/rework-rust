//! What the cell hands to who needs help: its resources, sent to a member from
//! a case, and the message it leaves in a channel for members to write to it.
use runique::prelude::*;

use super::saved::{PanelText, Resource};
use crate::pages::dashboard::shared::{form_choices::Choice, translated_texts::text};

/// The most resources the bot keeps.
const MOST_RESOURCES: usize = 10;
/// The languages a resource may be for.
const LANGUAGES: [&str; 6] = ["fr", "en", "de", "es", "it", "pt"];
/// The longest text the bot posts.
const LONGEST_PANEL_TEXT: usize = 1500;

/// As `wb_resources` of `components/wellbeing/resources.html` takes it.
#[derive(Serialize)]
pub struct Help {
    resources: Vec<Resource>,
    /// The card of a resource to write.
    blank: Resource,
    languages: [&'static str; 6],
    most: usize,
}

impl Help {
    pub fn of(resources: Vec<Resource>) -> Self {
        Self {
            resources,
            blank: Resource::default(),
            languages: LANGUAGES,
            most: MOST_RESOURCES,
        }
    }
}

/// As `wb_report_panel` of `components/wellbeing/resources.html` takes it.
#[derive(Serialize)]
pub struct Panel {
    /// The members report to the cell from Discord.
    is_open: bool,
    /// The bot's own texts, in the language of the server; the first is the usual one.
    texts: Vec<Written>,
    channels: Vec<Choice>,
    longest: usize,
}

#[derive(Serialize)]
struct Written {
    id: String,
    label: String,
    text: String,
    /// The text as Discord shows it, without the marks of bold.
    shown: String,
}

impl Panel {
    pub fn of(is_open: bool, texts: Vec<PanelText>, channels: Vec<Choice>) -> Self {
        Self {
            is_open,
            texts: texts
                .into_iter()
                .map(|written| Written {
                    label: match written.id.as_str() {
                        "listening" => text("wb_panel_template_listening"),
                        "short" => text("wb_panel_template_short"),
                        "staff" => text("wb_panel_template_staff"),
                        "anonymous" => text("wb_panel_template_anonymous"),
                        other => other.to_string(),
                    },
                    shown: written.text.replace("**", ""),
                    id: written.id,
                    text: written.text,
                })
                .collect(),
            channels,
            longest: LONGEST_PANEL_TEXT,
        }
    }
}
