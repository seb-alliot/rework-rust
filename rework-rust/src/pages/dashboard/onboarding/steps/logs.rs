//! How long the messages are kept, and the channel where what happens is published.
use runique::prelude::*;

use crate::{
    channel_picker::{AskedChannel, ChannelPicker},
    presets::retentions::RETENTIONS,
    screen_frame::Frame,
    server_content::ServerContent,
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use tools::writing::{
    kept_texts::kept_texts,
    translated_texts::{Texts, text},
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/logs.html";

const CHANNEL: AskedChannel = AskedChannel {
    id: "logs-channel",
    purpose: "logs",
    label: "onb_logs_channel_label",
    hint: "onb_logs_channel_hint",
    none: "onb_logs_channel_none",
    create: "onb_channel_create_logs",
    words: &["log", "journ"],
};

const TEXTS: &[&str] = &[
    "obx_continue",
    "obx_saving",
    "obx_skip",
    "onb_logs_lead",
    "onb_logs_preview_deleted",
    "onb_logs_retention_label",
    "onb_logs_title",
];

/// What `steps/logs.js` says.
const SAID: &[&str] = &[
    "obx_lg_author",
    "obx_lg_channel",
    "obx_lg_content",
    "onb_logs_preview_author",
    "onb_logs_preview_channel",
    "onb_logs_preview_content",
    "onb_logs_retention_note",
    "onb_logs_save_failed",
];

#[derive(Serialize)]
struct LogsScreen {
    frame: Frame,
    channel: ChannelPicker,
    retentions: Vec<RetentionCard>,
    said: &'static Texts,
    text: &'static Texts,
}

#[derive(Serialize)]
struct RetentionCard {
    key: &'static str,
    days: u32,
    label: String,
    pitch: String,
    detail: String,
    icon: &'static str,
}

pub async fn show_logs(visit: Visit) -> Result<Response, Failure> {
    let content = ServerContent::read(visit.guild_id()).await;
    let screen = LogsScreen {
        frame: Frame::of("logs"),
        channel: ChannelPicker::of(visit.guild_id(), &CHANNEL, content.channels),
        retentions: RETENTIONS
            .iter()
            .map(|retention| {
                let said =
                    |part: &str| text(&format!("onb_logs_retention_{}{part}", retention.key));
                RetentionCard {
                    key: retention.key,
                    days: retention.days,
                    label: said(""),
                    pitch: said("_pitch"),
                    detail: said("_detail"),
                    icon: retention.icon,
                }
            })
            .collect(),
        said: kept_texts(SAID),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}
