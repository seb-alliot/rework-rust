//! Where, when and how the server writes.
use runique::prelude::*;

use super::{answer::Sheet, overview::flow};
use administration_frame::{
    busy_hours::Heat,
    figures::{Bars, Ranked, compact, voice},
    message_content::Mix,
};
use tools::{
    figures::charts::Chart,
    writing::translated_texts::{counted, text, text_with},
};

const LINES: usize = 10;
const EMPTY: &str = "cns_nothing_measured_list";
#[derive(Serialize)]
pub struct Activity {
    channels: Bars,
    categories: Bars,
    flow: Option<Chart>,
    heat: Option<Heat>,
    content: Option<Mix>,
}

impl Activity {
    pub fn of(sheet: &Sheet) -> Self {
        let channels = sheet.channels.iter().map(|channel| {
            let name = channel.name.clone();
            let name = name.unwrap_or_else(|| text("cns_channel_deleted"));
            Ranked::new(format!("#{name}"), channel.messages)
                .said_beside(channel.category_name.clone().unwrap_or_default())
        });
        let categories = sheet.categories.iter().map(|category| {
            let name = category.name.clone();
            let channels = counted(category.channels, "cns_channel_one", "cns_channel_many");
            let about = if category.voice_minutes > 0.0 {
                let time = voice(category.voice_minutes);
                format!(
                    "{channels} · {}",
                    text_with("cns_voice_time", &[("time", &time)])
                )
            } else {
                channels
            };
            Ranked::new(
                name.unwrap_or_else(|| text("cns_no_category")),
                category.messages,
            )
            .said_beside(about)
        });
        Self {
            channels: Bars::written(channels.collect(), EMPTY, LINES, compact),
            categories: Bars::written(categories.collect(), EMPTY, LINES, compact),
            flow: flow(&sheet.series),
            heat: sheet.heat.as_deref().map(Heat::of),
            content: sheet.content.as_ref().map(Mix::of),
        }
    }
}
