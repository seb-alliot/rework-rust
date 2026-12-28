//! The rewards that fall in a channel: where, and how often. An interruption is worth
//! something as long as it is rare: a pace is picked, not a number of minutes.
use runique::prelude::*;

use crate::{
    PATH,
    channel_picker::{AskedChannel, ChannelPicker},
    screen_frame::Frame,
    server_content::ServerContent,
    server_language::ServerLanguage,
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use forms_server_settings::FirstDrops;
use tools::{
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/animation-drops.html";

const CHANNEL: AskedChannel = AskedChannel {
    id: "drop-channel",
    purpose: "drops",
    label: "onb_drops_channel_label",
    hint: "",
    none: "onb_pick_none_channel",
    create: "onb_channel_create_drops",
    words: &["general", "général", "chat", "discussion"],
};

const TEXTS: &[&str] = &[
    "obx_continue",
    "obx_saving",
    "obx_skip",
    "onb_drops_lead",
    "onb_drops_preview_button",
    "onb_drops_preview_title",
    "onb_drops_rhythm_label",
    "onb_drops_title",
];

/// What `steps/animation-drops.js` says.
const SAID: &[&str] = &[
    "api_ok_update_drop_global_settings",
    "api_ok_update_drop_type_settings",
    "obx_dr_reward",
    "obx_dr_reward_value",
    "onb_drops_channel_required",
    "onb_drops_interval_note",
    "onb_drops_preview_line",
    "onb_drops_save_failed",
];

const USUAL_RHYTHM: &str = "standard";

/// Its key, its icon, and the minutes between two drops.
const RHYTHMS: [(&str, &str, i32); 3] = [
    ("rare", "moon", 720),
    (USUAL_RHYTHM, "sun", 240),
    ("frequent", "zap", 90),
];

#[derive(Serialize)]
struct DropsScreen {
    address: String,
    form: &'static str,
    frame: Frame,
    channel: ChannelPicker,
    usual_channel: String,
    rhythms: Vec<RhythmCard>,
    choices: Choices,
    said: &'static Texts,
    text: &'static Texts,
}

#[derive(Serialize)]
struct RhythmCard {
    key: &'static str,
    label: String,
    pitch: String,
    detail: String,
    icon: &'static str,
}

/// What `steps/animation-drops.js` starts from.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Choices {
    minutes: HashMap<&'static str, i32>,
    usual_rhythm: &'static str,
    /// Written in the preview when none is picked.
    usual_channel: String,
}

pub async fn show_animation_drops(visit: Visit) -> Result<Response, Failure> {
    let (language, content) = tokio::join!(
        ServerLanguage::of(&visit),
        ServerContent::read(visit.guild_id()),
    );
    let usual_channel = language.text("bot_ch_general");
    let screen = DropsScreen {
        address: link_to(visit.guild_id(), PATH),
        form: FirstDrops::NAME,
        frame: Frame::of("animation-drops"),
        channel: ChannelPicker::of(visit.guild_id(), &CHANNEL, content.channels).required(),
        usual_channel: usual_channel.clone(),
        rhythms: RHYTHMS.into_iter().map(RhythmCard::of).collect(),
        choices: Choices {
            minutes: RHYTHMS
                .into_iter()
                .map(|(key, _, minutes)| (key, minutes))
                .collect(),
            usual_rhythm: USUAL_RHYTHM,
            usual_channel,
        },
        said: kept_texts(SAID),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}

/// `None` for a pace that isn't offered.
pub fn minutes_between_drops(rhythm: &str) -> Option<i32> {
    let mut offered = RHYTHMS.into_iter();
    offered
        .find(|(key, ..)| *key == rhythm)
        .map(|(.., minutes)| minutes)
}

impl RhythmCard {
    fn of((key, icon, _): (&'static str, &'static str, i32)) -> Self {
        let said = |end: &str| text(&format!("onb_drops_rhythm_{key}{end}"));
        Self {
            key,
            label: said(""),
            pitch: said("_pitch"),
            detail: said("_detail"),
            icon,
        }
    }
}
