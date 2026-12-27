//! What the cell hands to who needs help: its resources, sent to a member from
//! a case, and the message it leaves in a channel for members to write to it.
use runique::prelude::*;
use std::borrow::Cow;

use crate::saved::{PanelText, Resource};
use guild_wellbeing::formulaires::MOST_RESOURCES;
use tools::{forms::form_choices::Choice, writing::translated_texts::text};

/// The languages a resource may be for.
pub const LANGUAGES: [&str; 6] = ["fr", "en", "de", "es", "it", "pt"];
/// The longest text the bot posts.
const LONGEST_PANEL_TEXT: usize = 1500;

/// As `wb_resources` of `components/wellbeing/resources.html` takes it.
#[derive(Serialize)]
pub struct Help<'a> {
    resources: &'a [Resource],
    languages: [&'static str; 6],
    most: usize,
}

impl<'a> Help<'a> {
    pub fn of(resources: &'a [Resource]) -> Self {
        Self {
            resources,
            languages: LANGUAGES,
            most: MOST_RESOURCES,
        }
    }
}

/// As `wb_report_panel` of `components/wellbeing/resources.html` takes it.
#[derive(Serialize)]
pub struct Panel<'a> {
    /// The members report to the cell from Discord.
    is_open: bool,
    /// The bot's own texts, in the language of the server; the first is the usual one.
    texts: Vec<Written<'a>>,
    channels: &'a [Choice],
    longest: usize,
}

#[derive(Serialize)]
struct Written<'a> {
    id: &'a str,
    label: Cow<'a, str>,
    text: &'a str,
    /// The text as Discord shows it, without the marks of bold.
    shown: String,
}

impl<'a> Panel<'a> {
    pub fn of(is_open: bool, texts: &'a [PanelText], channels: &'a [Choice]) -> Self {
        Self {
            is_open,
            texts: texts
                .iter()
                .map(|written| Written {
                    label: match written.id.as_str() {
                        "listening" => text("wb_panel_template_listening").into(),
                        "short" => text("wb_panel_template_short").into(),
                        "staff" => text("wb_panel_template_staff").into(),
                        "anonymous" => text("wb_panel_template_anonymous").into(),
                        other => Cow::Borrowed(other),
                    },
                    shown: written.text.replace("**", ""),
                    id: &written.id,
                    text: &written.text,
                })
                .collect(),
            channels,
            longest: LONGEST_PANEL_TEXT,
        }
    }
}
