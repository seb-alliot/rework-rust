//! The quests: ordinary things to do, rewarded, that come back. The form of each is on
//! the screen; `steps/animation.js` sends those that are picked.
use runique::prelude::*;

use super::SentField;
use crate::{
    PATH,
    presets::quests::{QUESTS, Quest},
    screen_frame::Frame,
    server_language::ServerLanguage,
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use form_shared::page_form::{PageForm, line_start};
use guild_quests::formulaires::{QuestForm, REWARDS};
use tools::{
    discord::discord_text::{Piece, pieces},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/animation.html";

const TEXTS: &[&str] = &[
    "obx_continue",
    "obx_creating",
    "obx_skip",
    "onb_quests_lead",
    "onb_quests_preview_title",
    "onb_quests_title",
];

/// What `steps/animation.js` says.
const SAID: &[&str] = &[
    "onb_quests_empty",
    "onb_quests_preview_progress",
    "onb_quests_reward_note",
    "onb_quests_save_failed",
    "onb_quests_selected",
];

#[derive(Serialize)]
struct QuestsScreen {
    address: String,
    form: &'static str,
    frame: Frame,
    channel: String,
    quests: Vec<ShownQuest>,
    choices: Choices,
    said: &'static Texts,
    text: &'static Texts,
}

#[derive(Serialize)]
struct ShownQuest {
    key: &'static str,
    name: String,
    description: String,
    emoji: Vec<Piece>,
    pace: String,
    reward: String,
    sent: Vec<SentField>,
}

/// What `steps/animation.js` starts from.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Choices {
    quests: Vec<QuestLine>,
    /// The currency of who set none up, inside a sentence.
    usual_currency: String,
}

/// A quest in the preview.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct QuestLine {
    key: &'static str,
    name: String,
    emoji: &'static str,
    value: String,
    is_usual: bool,
}

pub async fn show_animation(visit: Visit) -> Result<Response, Failure> {
    let language = ServerLanguage::of(&visit).await;
    let quests: Vec<ShownQuest> = QUESTS
        .iter()
        .map(|quest| ShownQuest::of(quest, language))
        .collect();
    let lines = QUESTS.iter().zip(&quests).map(|(quest, shown)| QuestLine {
        key: quest.key,
        name: shown.name.clone(),
        emoji: quest.emoji,
        value: format!("{} - {}", shown.description, shown.reward),
        is_usual: quest.is_usual,
    });
    let screen = QuestsScreen {
        address: link_to(visit.guild_id(), PATH),
        form: QuestForm::NAME,
        frame: Frame::of("animation"),
        channel: language.text("bot_ch_quests"),
        choices: Choices {
            quests: lines.collect(),
            usual_currency: language.text("bot_currency_coins_lc"),
        },
        quests,
        said: kept_texts(SAID),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}

impl ShownQuest {
    fn of(quest: &Quest, language: ServerLanguage) -> Self {
        let (name, description) = quest.written(language);
        let (coins, xp) = (quest.coins.to_string(), quest.xp.to_string());
        let first = |field: &str| format!("{}{field}", line_start("", REWARDS, 0));
        let sent = vec![
            SentField::new("name", &name),
            SentField::new("description", &description),
            SentField::new("objective", quest.objective),
            SentField::new("target", &quest.target.to_string()),
            SentField::new("windowHours", &quest.window_hours.to_string()),
            SentField::new("rewardCoins", &coins),
            // The number of each reward, then what it is.
            SentField::new(REWARDS, "0"),
            SentField::new(&first("type"), "LEVEL_XP"),
            SentField::new(&first("amount"), &xp),
        ];
        Self {
            key: quest.key,
            name,
            description,
            emoji: pieces(quest.emoji),
            pace: text(if quest.is_daily() {
                "onb_quests_daily"
            } else {
                "onb_quests_weekly"
            }),
            reward: text_with("onb_quests_reward", &[("coins", &coins), ("xp", &xp)]),
            sent,
        }
    }
}
