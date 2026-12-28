//! How fast the levels go up, and the roles they give: those the bot makes, or some the
//! server has. `steps/levels.js` keeps the preview up to date.
use std::collections::BTreeMap;

use runique::prelude::*;

use crate::{
    PATH,
    level_choices::{LADDERS, LEVELS, RHYTHMS, Rhythm, Tier, USUAL_COUNT, USUAL_RHYTHM},
    screen_frame::Frame,
    server_content::{ServerContent, ServerRole},
    server_language::ServerLanguage,
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use forms_server_settings::FirstLevels;
use tools::{
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/levels.html";

const TEXTS: &[&str] = &[
    "obx_lv_apply",
    "obx_lv_count",
    "obx_lv_count_aria",
    "obx_lv_create",
    "obx_lv_create_pitch",
    "obx_lv_existing",
    "obx_lv_existing_pitch",
    "obx_lv_lead",
    "obx_lv_no_role",
    "obx_lv_no_roles",
    "obx_lv_preview_title",
    "obx_lv_roles",
    "obx_lv_roles_desc",
    "obx_lv_tiers",
    "obx_lv_title",
    "obx_recommended",
    "obx_saving",
    "obx_skip",
    "ppan_optional",
];

/// What `steps/levels.js` says.
const SAID: &[&str] = &[
    "obx_lv_cooldown",
    "obx_lv_gain_msg",
    "obx_lv_gain_msg_value",
    "obx_lv_gain_voice",
    "obx_lv_gain_voice_value",
    "obx_lv_preview_desc",
    "obx_lv_preview_title",
    "obx_lv_range",
    "obx_lv_role_unlocked",
    "onb_levels_save_failed",
];

#[derive(Serialize)]
struct LevelsScreen {
    address: String,
    form: &'static str,
    frame: Frame,
    rhythms: Vec<Card>,
    usual_rhythm: &'static str,
    ladders: Vec<Card>,
    counts: [usize; 5],
    has_roles: bool,
    roles: Vec<RoleChoice>,
    rewards: Vec<Reward>,
    choices: Choices,
    said: &'static Texts,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Card {
    key: &'static str,
    label: String,
    pitch: String,
    detail: String,
    icon: &'static str,
}

/// An option of `searchable_select`.
#[derive(Serialize)]
struct RoleChoice {
    id: String,
    name: String,
    /// Empty for a role without any.
    color: String,
}

/// A level a role of the server may be given at.
#[derive(Serialize)]
struct Reward {
    level: i32,
    field: String,
    label: String,
    picks: String,
}

/// What `steps/levels.js` draws the preview from.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Choices {
    rhythms: &'static [Rhythm],
    usual_rhythm: &'static str,
    /// By family of names, then by number of roles: the lowest role first.
    ladders: BTreeMap<&'static str, BTreeMap<usize, Vec<Tier>>>,
    usual_count: usize,
    has_roles: bool,
}

pub async fn show_levels(visit: Visit) -> Result<Response, Failure> {
    let (language, server) = tokio::join!(
        ServerLanguage::of(&visit),
        ServerContent::read(visit.guild_id()),
    );
    let roles: Vec<RoleChoice> = server.roles.into_iter().map(RoleChoice::of).collect();
    let card = |key, label, pitch, detail: &str, icon| Card {
        key,
        label: text(label),
        pitch: text(pitch),
        detail: if detail.is_empty() {
            String::new()
        } else {
            text(detail)
        },
        icon,
    };
    let screen = LevelsScreen {
        address: link_to(visit.guild_id(), PATH),
        form: FirstLevels::NAME,
        frame: Frame::of("levels"),
        rhythms: RHYTHMS
            .iter()
            .map(|one| card(one.key, one.label, one.pitch, one.detail, one.icon))
            .collect(),
        usual_rhythm: USUAL_RHYTHM,
        ladders: LADDERS
            .iter()
            .map(|one| card(one.key, one.label, one.pitch, "", one.icon))
            .collect(),
        counts: LEVELS.map(<[i32]>::len),
        has_roles: !roles.is_empty(),
        choices: Choices::of(language, !roles.is_empty()),
        roles,
        rewards: FirstLevels::TIERS.into_iter().map(Reward::at).collect(),
        said: kept_texts(SAID),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}

impl Choices {
    fn of(language: ServerLanguage, has_roles: bool) -> Self {
        let counts = LEVELS.map(<[i32]>::len);
        Self {
            rhythms: &RHYTHMS,
            usual_rhythm: USUAL_RHYTHM,
            ladders: LADDERS
                .iter()
                .map(|ladder| {
                    let tiers = |count| Some((count, ladder.tiers(count, language)?));
                    (ladder.key, counts.into_iter().filter_map(tiers).collect())
                })
                .collect(),
            usual_count: USUAL_COUNT,
            has_roles,
        }
    }
}

impl RoleChoice {
    fn of(role: ServerRole) -> Self {
        Self {
            id: role.id,
            name: format!("@{}", role.name),
            color: role.color.unwrap_or_default(),
        }
    }
}

impl Reward {
    fn at(level: i32) -> Self {
        let written = level.to_string();
        let with_level = |name| text_with(name, &[("level", &written)]);
        Self {
            level,
            field: FirstLevels::role_field(level),
            label: with_level("obx_lv_level"),
            picks: with_level("obx_lv_reward_aria"),
        }
    }
}
