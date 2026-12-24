//! `/dashboard/{guild_id}/economy-setup`: a pace sets the daily earnings, their
//! delay, the energy and the work at once, as `EconomyQuickSetup.svelte` and
//! `EconomyPresetPicker.svelte`. Only those eleven fields are written: the rest
//! of the economy doesn't depend on it.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    translation::current_lang,
};

use super::{
    MODULE,
    answer::{Config, Saved},
};
use crate::common::response::Failure;
use crate::guild::economy;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        htmx_forms::is_from_htmx,
        member_visit::{Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, number, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/economy/quick_setup.html";
/// What picking a pace changes, for htmx.
const PART: &str = "pages/dashboard/economy/_quick_setup_content.html";
pub const PATH: &str = "/economy-setup";

const TEXTS: &[&str] = &[
    "common_cancel",
    "common_reason_no_changes",
    "common_reason_no_permission",
    "eco_config_load_failed",
    "eco_preset_calm_desc",
    "eco_preset_calm_name",
    "eco_preset_custom_desc",
    "eco_preset_custom_name",
    "eco_preset_generous_desc",
    "eco_preset_generous_name",
    "eco_preset_standard_desc",
    "eco_preset_standard_name",
    "eco_presets_active",
    "eco_presets_already_saved",
    "eco_presets_desc",
    "eco_presets_module_off",
    "eco_presets_open_advanced",
    "eco_presets_recommended",
    "eco_presets_save",
    "eco_presets_save_hint",
    "eco_presets_selected",
    "eco_presets_tile_cooldown",
    "eco_presets_tile_daily",
    "eco_presets_tile_energy",
    "eco_presets_tile_per_day",
    "eco_presets_title",
    "eco_quick_setup_desc",
    "eco_quick_setup_title",
    "mp_module_off_title",
    "nav_modules",
];

/// The eleven values of a pace, in the order the bot names them.
#[derive(Clone, Copy, PartialEq)]
struct Pace {
    daily_reward_min: i64,
    daily_reward_max: i64,
    daily_cooldown_hour: i64,
    adventure_cooldown_min: i64,
    max_energy: i64,
    energy_recovery_per_hour: i64,
    work_reward_min: i64,
    work_reward_max: i64,
    work_level_bonus: i64,
    work_cooldown_min: i64,
    work_xp_reward: i64,
}

/// `id`, icon, recommended, values: as `ECONOMY_PRESETS` of `economyPresets.ts`.
const PRESETS: [(&str, &str, bool, Pace); 3] = [
    (
        "calm",
        "clock",
        false,
        Pace {
            daily_reward_min: 25,
            daily_reward_max: 75,
            daily_cooldown_hour: 24,
            adventure_cooldown_min: 60,
            max_energy: 60,
            energy_recovery_per_hour: 5,
            work_reward_min: 25,
            work_reward_max: 60,
            work_level_bonus: 5,
            work_cooldown_min: 120,
            work_xp_reward: 10,
        },
    ),
    (
        "standard",
        "star",
        true,
        Pace {
            daily_reward_min: 50,
            daily_reward_max: 150,
            daily_cooldown_hour: 20,
            adventure_cooldown_min: 30,
            max_energy: 100,
            energy_recovery_per_hour: 10,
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
        false,
        Pace {
            daily_reward_min: 100,
            daily_reward_max: 250,
            daily_cooldown_hour: 12,
            adventure_cooldown_min: 15,
            max_energy: 150,
            energy_recovery_per_hour: 20,
            work_reward_min: 100,
            work_reward_max: 200,
            work_level_bonus: 20,
            work_cooldown_min: 30,
            work_xp_reward: 25,
        },
    ),
];

impl Pace {
    fn of(config: &Config) -> Self {
        Self {
            daily_reward_min: config.daily_reward_min,
            daily_reward_max: config.daily_reward_max,
            daily_cooldown_hour: config.daily_cooldown_hour,
            adventure_cooldown_min: config.adventure_cooldown_min,
            max_energy: config.max_energy,
            energy_recovery_per_hour: config.energy_recovery_per_hour,
            work_reward_min: config.work_reward_min,
            work_reward_max: config.work_reward_max,
            work_level_bonus: config.work_level_bonus,
            work_cooldown_min: config.work_cooldown_min,
            work_xp_reward: config.work_xp_reward,
        }
    }

    fn fields(&self) -> [(&'static str, i64); 11] {
        [
            ("dailyRewardMin", self.daily_reward_min),
            ("dailyRewardMax", self.daily_reward_max),
            ("dailyCooldownHour", self.daily_cooldown_hour),
            ("adventureCooldownMin", self.adventure_cooldown_min),
            ("maxEnergy", self.max_energy),
            ("energyRecoveryPerHour", self.energy_recovery_per_hour),
            ("workRewardMin", self.work_reward_min),
            ("workRewardMax", self.work_reward_max),
            ("workLevelBonus", self.work_level_bonus),
            ("workCooldownMin", self.work_cooldown_min),
            ("workXpReward", self.work_xp_reward),
        ]
    }

    /// Coins earned a day by the daily: what makes two paces comparable.
    fn daily_coins(&self) -> i64 {
        let average = (self.daily_reward_min + self.daily_reward_max) as f64 / 2.0;
        let claims = 24.0 / self.daily_cooldown_hour.max(1) as f64;
        (average * claims).round() as i64
    }

    /// Hours to fill the energy from nothing.
    fn refill_hours(&self) -> i64 {
        (self.max_energy as f64 / self.energy_recovery_per_hour.max(1) as f64).round() as i64
    }
}

#[derive(Serialize)]
struct QuickSetupPage {
    is_off: bool,
    modules: String,
    address: String,
    may_manage: bool,
    /// `None` when the bot doesn't answer.
    setup: Option<Setup>,
    text: Texts,
}

#[derive(Serialize)]
struct Setup {
    is_on: bool,
    cards: Vec<Card>,
    /// The tiles of « Custom », when no pace is saved.
    custom: Option<Tiles>,
    /// The economy, where « Custom » leads.
    detail: String,
    currency_note: Option<String>,
}

#[derive(Serialize)]
struct Card {
    id: &'static str,
    icon: &'static str,
    name: String,
    description: String,
    is_recommended: bool,
    /// What is saved now.
    is_active: bool,
    tiles: Tiles,
}

#[derive(Serialize)]
struct Tiles {
    daily: String,
    cooldown: String,
    per_day: String,
    energy: String,
    adventure: String,
    work: String,
}

/// What choosing the pace `id` writes; `None` for one that isn't there.
pub fn values_of(id: Option<&str>) -> Option<Value> {
    let (.., pace) = PRESETS.iter().find(|(known, ..)| Some(*known) == id)?;
    let values = pace.fields().into_iter();
    let values: Map<_, _> = values
        .map(|(name, value)| (name.to_string(), json!(value)))
        .collect();
    Some(Value::Object(values))
}

pub async fn quick_setup(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    show(&engine, &visit, request).await
}

/// The whole page, or its part for htmx.
pub async fn show(engine: &AEngine, visit: &Visit, request: Page) -> Result<Response, Failure> {
    let (shell, answer) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Saved>(economy::settings::read(
            visit.engine(),
            visit.member.clone()
        )),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let setup = answer
        .filter(|_| !is_off)
        .map(|Saved { config }| setup_of(&config, &link_to(id, "/economy")));
    let page = QuickSetupPage {
        is_off,
        modules: link_to(id, "/modules"),
        address: link_to(id, PATH),
        may_manage,
        setup,
        text: texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "quick_setup", &page))
}

fn setup_of(config: &Config, economy: &str) -> Setup {
    let saved = Pace::of(config);
    let active = PRESETS.iter().find(|(.., values)| *values == saved);
    let cards = PRESETS
        .iter()
        .map(|&(id, icon, is_recommended, values)| Card {
            id,
            icon,
            name: text(&format!("eco_preset_{id}_name")),
            description: text(&format!("eco_preset_{id}_desc")),
            is_recommended,
            is_active: values == saved,
            tiles: tiles(&values),
        })
        .collect();
    Setup {
        is_on: config.enabled,
        cards,
        custom: active.is_none().then(|| tiles(&saved)),
        detail: economy.to_string(),
        currency_note: (!config.currency_name.is_empty()).then(|| {
            text_with(
                "eco_presets_currency_note",
                &[("currency", &config.currency_name)],
            )
        }),
    }
}

fn tiles(pace: &Pace) -> Tiles {
    Tiles {
        daily: format!("{} – {}", pace.daily_reward_min, pace.daily_reward_max),
        cooldown: format!("{} h", pace.daily_cooldown_hour),
        per_day: format!("≈ {}", number(pace.daily_coins())),
        energy: format!(
            "{} · {}",
            pace.max_energy,
            text_with(
                "eco_presets_energy_refill",
                &[("hours", &pace.refill_hours().to_string())]
            )
        ),
        adventure: text_with(
            "eco_presets_adventure",
            &[("minutes", &pace.adventure_cooldown_min.to_string())],
        ),
        work: text_with(
            "eco_presets_work",
            &[
                ("min", &pace.work_reward_min.to_string()),
                ("max", &pace.work_reward_max.to_string()),
                ("every", &short_duration(pace.work_cooldown_min)),
            ],
        ),
    }
}

/// `1 h 30 min`, as `formatDuration` writes it with `Intl`'s short units.
fn short_duration(minutes: i64) -> String {
    if minutes <= 0 {
        return String::new();
    }
    let is_french = current_lang().code() == "fr";
    let (days, hours, rest) = (minutes / 1440, minutes % 1440 / 60, minutes % 60);
    let mut parts = Vec::new();
    if days > 0 {
        parts.push(match (is_french, days) {
            (true, _) => format!("{days} j"),
            (false, 1) => "1 day".to_string(),
            (false, _) => format!("{days} days"),
        });
    }
    if hours > 0 {
        parts.push(if is_french {
            format!("{hours} h")
        } else {
            format!("{hours} hr")
        });
    }
    if rest > 0 {
        parts.push(format!("{rest} min"));
    }
    parts.join(" ")
}
