//! `/dashboard/{guild_id}/security/quick-setup`: the protection levels, which
//! set the AutoMod filters and the anti-raid thresholds at once, as
//! `SecurityQuickSetup.svelte` and `AutomodPresetPicker.svelte`. A level only
//! writes its own fields (`AUTOMOD_PRESETS` of `@kotbo/shared`): both PATCH
//! leave the others as they are.
use runique::prelude::serde_json::{Map, Value, json};
use runique::prelude::*;

use crate::common::response::Failure;
use crate::guild::access::Own;
use crate::guild::automod;
use crate::guild::raid_protection;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/quick_setup.html";
const PATH: &str = "/security/quick-setup";
const MODULE: &str = "automod";
/// The switches a level counts: `AUTOMOD_FILTER_TOTAL`.
const SWITCHES: usize = 12;

const TEXTS: &[&str] = &[
    "am_preset_custom_desc",
    "am_preset_custom_name",
    "am_presets_active",
    "am_presets_already_saved",
    "am_presets_desc",
    "am_presets_open_advanced",
    "am_presets_recommended",
    "am_presets_save",
    "am_presets_save_hint",
    "am_presets_selected",
    "am_presets_tile_filters",
    "am_presets_tile_raid",
    "am_presets_tile_sanction",
    "am_presets_tile_spam",
    "am_presets_title",
    "am_presets_untouched",
    "am_toast_saved",
    "common_cancel",
    "common_reason_no_changes",
    "common_reason_no_permission",
    "mp_module_off_title",
    "nav_modules",
    "nav_security_quick_setup",
    "qsx_desc",
    "sec_quick_setup_title",
    "sec_quick_setup_unavailable",
];

/// A level: its id, its icon, whether it is the advised one.
pub(in crate::pages::dashboard) struct Level {
    pub(in crate::pages::dashboard) id: &'static str,
    icon: &'static str,
    is_recommended: bool,
    pub(in crate::pages::dashboard) filters: Value,
    pub(in crate::pages::dashboard) raid: Value,
}

/// Also those of the setup of a server (`onboarding/quick_setup.rs`).
pub(in crate::pages::dashboard) fn levels() -> [Level; 3] {
    [
        Level {
            id: "light",
            icon: "shield",
            is_recommended: false,
            filters: json!({
                "spamEnabled": true, "spamLimit": 8, "spamIntervalSeconds": 5, "spamAction": "WARN",
                "linksEnabled": false, "linksAction": "DELETE_AND_WARN",
                "capsEnabled": false, "capsThresholdPercent": 80, "capsMinLength": 10,
                "emojisEnabled": false, "emojisLimit": 15,
                "mentionsEnabled": true, "mentionsLimit": 8,
                "ghostPingEnabled": false, "ghostPingAction": "ALERT",
                "antiEveryoneEnabled": true, "antiEveryoneAction": "DELETE_AND_WARN",
                "profanityEnabled": false, "profanityAction": "BLOCK", "profanityTimeoutSec": 60,
                "inviteFilterEnabled": false, "inviteFilterAction": "BLOCK", "inviteFilterTimeoutSec": 60,
            }),
            raid: json!({
                "antiRaidEnabled": false, "antiRaidJoinThreshold": 15, "antiRaidJoinWindowSec": 60, "antiRaidAction": "LOCK", "antiRaidAutoDisableMinutes": 30,
                "scamFilterEnabled": true, "scamFilterAction": "DELETE", "scamFilterTimeoutMin": 60,
                "scamImageFilterEnabled": false,
            }),
        },
        Level {
            id: "standard",
            icon: "shield-check",
            is_recommended: true,
            filters: json!({
                "spamEnabled": true, "spamLimit": 5, "spamIntervalSeconds": 5, "spamAction": "TIMEOUT",
                "linksEnabled": true, "linksAction": "DELETE_AND_WARN",
                "capsEnabled": true, "capsThresholdPercent": 80, "capsMinLength": 10,
                "emojisEnabled": true, "emojisLimit": 10,
                "mentionsEnabled": true, "mentionsLimit": 5,
                "ghostPingEnabled": true, "ghostPingAction": "ALERT",
                "antiEveryoneEnabled": true, "antiEveryoneAction": "DELETE_AND_WARN",
                "profanityEnabled": true, "profanityAction": "BLOCK", "profanityTimeoutSec": 60,
                "inviteFilterEnabled": true, "inviteFilterAction": "BLOCK", "inviteFilterTimeoutSec": 60,
            }),
            raid: json!({
                "antiRaidEnabled": true, "antiRaidJoinThreshold": 10, "antiRaidJoinWindowSec": 60, "antiRaidAction": "LOCK", "antiRaidAutoDisableMinutes": 30,
                "scamFilterEnabled": true, "scamFilterAction": "DELETE_AND_TIMEOUT", "scamFilterTimeoutMin": 60,
                "scamImageFilterEnabled": true,
            }),
        },
        Level {
            id: "strict",
            icon: "shield-alert",
            is_recommended: false,
            filters: json!({
                "spamEnabled": true, "spamLimit": 3, "spamIntervalSeconds": 5, "spamAction": "TIMEOUT",
                "linksEnabled": true, "linksAction": "DELETE_AND_WARN",
                "capsEnabled": true, "capsThresholdPercent": 60, "capsMinLength": 8,
                "emojisEnabled": true, "emojisLimit": 5,
                "mentionsEnabled": true, "mentionsLimit": 3,
                "ghostPingEnabled": true, "ghostPingAction": "WARN",
                "antiEveryoneEnabled": true, "antiEveryoneAction": "DELETE_AND_WARN",
                "profanityEnabled": true, "profanityAction": "BLOCK", "profanityTimeoutSec": 300,
                "inviteFilterEnabled": true, "inviteFilterAction": "BLOCK", "inviteFilterTimeoutSec": 300,
            }),
            raid: json!({
                "antiRaidEnabled": true, "antiRaidJoinThreshold": 5, "antiRaidJoinWindowSec": 60, "antiRaidAction": "LOCK", "antiRaidAutoDisableMinutes": 60,
                "scamFilterEnabled": true, "scamFilterAction": "DELETE_AND_TIMEOUT", "scamFilterTimeoutMin": 180,
                "scamImageFilterEnabled": true,
            }),
        },
    ]
}

/// `/automod` and `/raid-protection`: their `config`, whole.
#[derive(Deserialize)]
struct Answer {
    config: Option<Map<String, Value>>,
}

#[derive(Serialize)]
struct QuickSetupPage {
    is_off: bool,
    modules: String,
    server: String,
    may_manage: bool,
    /// `None` when the bot doesn't answer.
    setup: Option<Setup>,
    text: Texts,
}

#[derive(Serialize)]
struct Setup {
    cards: Vec<Card>,
    /// The tiles of « Custom », when no level is saved.
    custom: Option<Tiles>,
    /// The filters, set one by one.
    detail: String,
}

#[derive(Serialize)]
struct Card {
    id: &'static str,
    icon: &'static str,
    name: String,
    description: String,
    is_recommended: bool,
    is_active: bool,
    /// What choosing it writes, each value as JSON.
    filters: Vec<(String, String)>,
    raid: Vec<(String, String)>,
    tiles: Tiles,
}

#[derive(Serialize)]
struct Tiles {
    filters: String,
    spam: String,
    sanction: String,
    raid: String,
}

pub async fn quick_setup(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
) -> Result<Response, Failure> {
    let (shell, filters, raid) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<Answer>(automod::filters::read(visit.engine(), visit.member.clone())),
        read_answer::<Answer>(raid_protection::settings::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    // The bot makes a missing raid config as it reads it; an older one answers
    // `null`, read as empty, as the Svelte page does.
    let setup = filters
        .zip(raid)
        .filter(|_| !is_off)
        .map(|(filters, raid)| {
            setup_of(
                &filters.config.unwrap_or_default(),
                &raid.config.unwrap_or_default(),
                link_to(id, "/security/filters"),
            )
        });
    let page = QuickSetupPage {
        is_off,
        modules: link_to(id, "/modules"),
        server: format!("/api/dashboard/guilds/{id}"),
        may_manage,
        setup,
        text: texts(TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "quick_setup", &page).await)
}

fn setup_of(filters: &Map<String, Value>, raid: &Map<String, Value>, detail: String) -> Setup {
    let holds = |level: &Value, saved: &Map<String, Value>| {
        level.as_object().is_some_and(|level| {
            level
                .iter()
                .all(|(key, value)| saved.get(key) == Some(value))
        })
    };
    let levels = levels();
    let active = levels
        .iter()
        .position(|level| holds(&level.filters, filters) && holds(&level.raid, raid));
    let written = |values: &Value| -> Vec<(String, String)> {
        values
            .as_object()
            .into_iter()
            .flatten()
            .map(|(key, value)| (key.clone(), value.to_string()))
            .collect()
    };
    let cards = levels
        .iter()
        .enumerate()
        .map(|(index, level)| Card {
            id: level.id,
            icon: level.icon,
            name: text(&format!("am_preset_{}_name", level.id)),
            description: text(&format!("am_preset_{}_desc", level.id)),
            is_recommended: level.is_recommended,
            is_active: active == Some(index),
            filters: written(&level.filters),
            raid: written(&level.raid),
            tiles: tiles(
                level.filters.as_object().unwrap_or(&Map::new()),
                level.raid.as_object().unwrap_or(&Map::new()),
            ),
        })
        .collect();
    Setup {
        cards,
        custom: active.is_none().then(|| tiles(filters, raid)),
        detail,
    }
}

fn tiles(filters: &Map<String, Value>, raid: &Map<String, Value>) -> Tiles {
    let is_on =
        |values: &Map<String, Value>, key: &str| values.get(key) == Some(&Value::Bool(true));
    let number = |values: &Map<String, Value>, key: &str| {
        values
            .get(key)
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .to_string()
    };
    let on = [
        "spamEnabled",
        "linksEnabled",
        "capsEnabled",
        "emojisEnabled",
        "mentionsEnabled",
        "ghostPingEnabled",
        "antiEveryoneEnabled",
        "profanityEnabled",
        "inviteFilterEnabled",
    ]
    .iter()
    .filter(|key| is_on(filters, key))
    .count()
        + [
            "antiRaidEnabled",
            "scamFilterEnabled",
            "scamImageFilterEnabled",
        ]
        .iter()
        .filter(|key| is_on(raid, key))
        .count();
    let off = || text("am_presets_tile_off");
    let spam_on = is_on(filters, "spamEnabled");
    let action = filters
        .get("spamAction")
        .and_then(Value::as_str)
        .unwrap_or_default();
    Tiles {
        filters: format!("{on} / {SWITCHES}"),
        spam: if spam_on {
            format!(
                "{} / {} s",
                number(filters, "spamLimit"),
                number(filters, "spamIntervalSeconds")
            )
        } else {
            off()
        },
        sanction: match (spam_on, action) {
            (false, _) => off(),
            (true, "WARN") => text("am_presets_sanction_warn"),
            (true, "TIMEOUT") => text("am_presets_sanction_timeout"),
            (true, other) => other.to_string(),
        },
        raid: if is_on(raid, "antiRaidEnabled") {
            text_with(
                "am_presets_tile_joins",
                &[
                    ("count", &number(raid, "antiRaidJoinThreshold")),
                    ("seconds", &number(raid, "antiRaidJoinWindowSec")),
                ],
            )
        } else {
            off()
        },
    }
}
