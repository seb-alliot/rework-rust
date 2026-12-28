//! How strict the moderation is, seen at work: the same messages go through a room, and
//! the level decides what becomes of them.
use runique::prelude::*;

use crate::{screen_frame::Frame, server_language::ServerLanguage};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use tools::writing::{
    kept_texts::kept_texts,
    translated_texts::{Texts, text},
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/moderation.html";
const USUAL_LEVEL: &str = "standard";

/// Its key, its texts and its icon.
type Level = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);
const LEVELS: [Level; 3] = [
    (
        "light",
        "obp_md_loose",
        "obp_md_loose_pitch",
        "obp_md_loose_detail",
        "smile",
    ),
    (
        USUAL_LEVEL,
        "obp_balanced",
        "obp_md_standard_pitch",
        "obp_md_standard_detail",
        "shield",
    ),
    (
        "strict",
        "obp_md_strict",
        "obp_md_strict_pitch",
        "obp_md_strict_detail",
        "lock",
    ),
];

const TEXTS: &[&str] = &[
    "obx_apply",
    "obx_md_lead",
    "obx_md_title",
    "obx_recommended",
    "obx_saving",
    "onb_sim_deleted_by",
    "onb_sim_held",
    "onb_sim_new_member",
    "onb_sim_replay",
    "onb_sim_title",
];

const CAPTIONS: &[&str] = &[
    "onb_sim_caption_light",
    "onb_sim_caption_standard",
    "onb_sim_caption_strict",
];

#[derive(Serialize)]
struct ModerationScreen {
    frame: Frame,
    levels: Vec<LevelCard>,
    usual_level: &'static str,
    scene: Scene,
    text: &'static Texts,
}

#[derive(Serialize)]
struct LevelCard {
    key: &'static str,
    label: String,
    pitch: String,
    detail: String,
    icon: &'static str,
}

/// For the component `onboarding_moderation_sim`.
#[derive(Serialize)]
struct Scene {
    channel: String,
    lines: Vec<Line>,
    captions: &'static Texts,
}

#[derive(Serialize)]
struct Line {
    author: &'static str,
    color: &'static str,
    said: String,
    is_newcomer: bool,
    fate: Option<Fate>,
}

/// What the moderation does of a message.
#[derive(Serialize)]
struct Fate {
    /// Put aside until its author is checked, else deleted.
    is_held: bool,
    /// The levels that do it, separated by a space.
    levels: &'static str,
    reason: String,
}

pub async fn show_moderation(visit: Visit) -> Result<Response, Failure> {
    let language = ServerLanguage::of(&visit).await;
    let screen = ModerationScreen {
        frame: Frame::of("moderation"),
        levels: LEVELS
            .into_iter()
            .map(|(key, label, pitch, detail, icon)| LevelCard {
                key,
                label: text(label),
                pitch: text(pitch),
                detail: text(detail),
                icon,
            })
            .collect(),
        usual_level: USUAL_LEVEL,
        scene: Scene {
            channel: language.text("bot_ch_general"),
            lines: lines(language),
            captions: kept_texts(CAPTIONS),
        },
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}

/// Nothing shocking: what the moderation removes the most often.
fn lines(language: ServerLanguage) -> Vec<Line> {
    let line = |author, color, said: String, fate| Line {
        author,
        color,
        said,
        is_newcomer: false,
        fate,
    };
    let deleted = |levels, reason| {
        Some(Fate {
            is_held: false,
            levels,
            reason: text(reason),
        })
    };
    let shouted = ["AAAAAAAA"; 5].join(" ");
    vec![
        line("Maë", "#3ba55d", language.text("bot_sim_patch"), None),
        line(
            "promo_bot",
            "#faa61a",
            language.text("bot_sim_promo"),
            deleted("light standard strict", "onb_sim_reason_invite"),
        ),
        line("Tom", "#5865f2", language.text("bot_sim_opinion"), None),
        line(
            "kkkkk",
            "#eb459e",
            shouted,
            deleted("standard strict", "onb_sim_reason_spam"),
        ),
        line(
            "kkkkk",
            "#eb459e",
            language.text("bot_sim_flood"),
            deleted("standard strict", "onb_sim_reason_flood"),
        ),
        Line {
            author: "user_84021",
            color: "#747f8d",
            said: language.text("bot_sim_hello"),
            is_newcomer: true,
            fate: Some(Fate {
                is_held: true,
                levels: "strict",
                reason: text("onb_sim_reason_young"),
            }),
        },
    ]
}
