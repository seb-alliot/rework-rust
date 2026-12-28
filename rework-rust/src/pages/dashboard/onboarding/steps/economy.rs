//! The currency of the server: its name, its emoji, and how fast it is earned.
//! `steps/economy.js` keeps the preview up to date and fills the form.
use runique::prelude::*;

use crate::{
    PATH, screen_frame::Frame, server_content::server_name, server_language::ServerLanguage,
};
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use dashboard_frame::visit::member_visit::Visit;
use form_shared::page_form::PageForm;
use guild_economy::formulaires::GameSettings;
use tools::{
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/economy.html";
pub(super) const USUAL_EMOJI: &str = "🪙";
const USUAL_RHYTHM: &str = "standard";
const LONGEST_SERVER_NAME: usize = 20;

const TEXTS: &[&str] = &[
    "d1_emoji_open_picker",
    "obx_continue",
    "obx_saving",
    "obx_skip",
    "onb_economy_emoji_clear",
    "onb_economy_emoji_label",
    "onb_economy_lead",
    "onb_economy_name_label",
    "onb_economy_preview_daily",
    "onb_economy_rhythm_label",
    "onb_economy_suggestions",
    "onb_economy_title",
];

/// What `steps/economy.js` says.
const SAID: &[&str] = &[
    "onb_economy_currency_name_required",
    "onb_economy_preview_balance",
    "onb_economy_preview_daily_line",
    "onb_economy_preview_daily_range",
    "onb_economy_save_failed",
];

/// Offered under the name of the currency, after that of the server.
const SUGGESTIONS: [(&str, &str); 5] = [
    ("bot_currency_coins", USUAL_EMOJI),
    ("bot_currency_gems", "💎"),
    ("bot_currency_tokens", "🎟️"),
    ("bot_currency_stars", "⭐"),
    ("bot_currency_hearts", "❤️"),
];
const OF_SERVER: &str = "✨";

/// How fast the currency is earned, under the names `GameSettings` gives its fields.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rhythm {
    daily_reward_min: i32,
    daily_reward_max: i32,
    daily_cooldown_hour: i32,
    work_reward_min: i32,
    work_reward_max: i32,
    work_level_bonus: i32,
    work_cooldown_min: i32,
    work_xp_reward: i32,
}

/// What of `GameSettings` a rhythm fills.
const FILLED: [&str; 8] = [
    "dailyRewardMin",
    "dailyRewardMax",
    "dailyCooldownHour",
    "workRewardMin",
    "workRewardMax",
    "workLevelBonus",
    "workCooldownMin",
    "workXpReward",
];

/// Its key, its icon and its values.
static RHYTHMS: [(&str, &str, Rhythm); 3] = [
    (
        "discreet",
        "feather",
        Rhythm {
            daily_reward_min: 20,
            daily_reward_max: 60,
            daily_cooldown_hour: 24,
            work_reward_min: 25,
            work_reward_max: 60,
            work_level_bonus: 5,
            work_cooldown_min: 120,
            work_xp_reward: 10,
        },
    ),
    (
        USUAL_RHYTHM,
        "sliders-horizontal",
        Rhythm {
            daily_reward_min: 50,
            daily_reward_max: 150,
            daily_cooldown_hour: 20,
            work_reward_min: 50,
            work_reward_max: 99,
            work_level_bonus: 10,
            work_cooldown_min: 60,
            work_xp_reward: 15,
        },
    ),
    (
        "generous",
        "zap",
        Rhythm {
            daily_reward_min: 120,
            daily_reward_max: 300,
            daily_cooldown_hour: 12,
            work_reward_min: 100,
            work_reward_max: 200,
            work_level_bonus: 20,
            work_cooldown_min: 30,
            work_xp_reward: 25,
        },
    ),
];

#[derive(Serialize)]
struct EconomyScreen {
    address: String,
    form: &'static str,
    filled: [&'static str; 8],
    frame: Frame,
    channel: String,
    suggestions: Vec<Suggestion>,
    rhythms: Vec<RhythmCard>,
    choices: Choices,
    said: &'static Texts,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Suggestion {
    name: String,
    emoji: &'static str,
}

#[derive(Serialize)]
struct RhythmCard {
    key: &'static str,
    label: String,
    pitch: String,
    detail: String,
    icon: &'static str,
}

/// What `steps/economy.js` starts from.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Choices {
    rhythms: HashMap<&'static str, &'static Rhythm>,
    usual_rhythm: &'static str,
    usual_name: String,
    /// The same inside a sentence, for a currency without any name yet.
    unnamed: String,
    usual_emoji: &'static str,
}

pub async fn show_economy(visit: Visit) -> Result<Response, Failure> {
    let (language, server) =
        tokio::join!(ServerLanguage::of(&visit), server_name(visit.guild_id()),);
    let of_server = server.map(|name| Suggestion {
        name: cut_text(&name, LONGEST_SERVER_NAME).to_owned(),
        emoji: OF_SERVER,
    });
    let others = SUGGESTIONS.into_iter().map(|(name, emoji)| Suggestion {
        name: language.text(name),
        emoji,
    });
    let screen = EconomyScreen {
        address: link_to(visit.guild_id(), PATH),
        form: GameSettings::NAME,
        filled: FILLED,
        frame: Frame::of("economy"),
        channel: language.text("bot_ch_economy"),
        suggestions: of_server.into_iter().chain(others).collect(),
        rhythms: RHYTHMS
            .iter()
            .map(|(key, icon, _)| RhythmCard::of(key, icon))
            .collect(),
        choices: Choices {
            rhythms: RHYTHMS
                .iter()
                .map(|(key, _, values)| (*key, values))
                .collect(),
            usual_rhythm: USUAL_RHYTHM,
            usual_name: language.text("bot_currency_coins"),
            unnamed: language.text("bot_currency_coins_lc"),
            usual_emoji: USUAL_EMOJI,
        },
        said: kept_texts(SAID),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}

impl RhythmCard {
    fn of(key: &'static str, icon: &'static str) -> Self {
        let said = |end: &str| text(&format!("onb_economy_rhythm_{key}{end}"));
        Self {
            key,
            label: said(""),
            pitch: said("_pitch"),
            detail: said("_detail"),
            icon,
        }
    }
}
