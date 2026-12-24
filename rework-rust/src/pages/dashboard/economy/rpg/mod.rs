//! `/dashboard/{guild_id}/rpg`: the game of the server, a tab at a time.
mod adventures;
mod bestiary;
mod dungeons;
mod figures;
mod fishing;
mod guilds;
pub mod lines;
mod prizes;
mod quests;
mod raid;
mod recipes;
mod titles;
mod tower;
pub mod writes;

use chrono_tz::Tz;
use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use self::{
    adventures::AdventuresTab, bestiary::BestiaryTab, dungeons::DungeonsTab, fishing::FishingTab,
    guilds::GuildsTab, quests::QuestsTab, raid::RaidTab, recipes::RecipesTab, titles::TitlesTab,
    tower::TowerTab,
};
use super::currency::Currency;
use crate::guild::economy;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::{
    common::response::Failure,
    pages::dashboard::{
        layout::page_frame::{self, Overview},
        shared::{
            emojis::Emojis,
            htmx_forms::is_from_htmx,
            measures::PageTab,
            member_visit::{Visit, render_page},
            page_links::link_to,
            translated_texts::{Texts, text, text_with, texts},
        },
    },
    settings::SETTINGS,
};

const TEMPLATE: &str = "pages/dashboard/economy/rpg.html";
/// The same without what is around it.
const PART: &str = "pages/dashboard/economy/_rpg_content.html";
const PATH: &str = "/rpg";
/// The module, and the section of the dashboard.
const MODULE: &str = "economy";

const TEXTS: &[&str] = &[
    "common_cancel",
    "common_close",
    "common_reason_fill_field",
    "common_reason_no_changes",
    "common_reason_no_permission",
    "common_save",
    "common_search",
    "eco_bestiary_badge_disabled",
    "eco_bestiary_btn_customize",
    "eco_bestiary_btn_disable",
    "eco_bestiary_btn_enable",
    "eco_bestiary_clan_bridge_desc",
    "eco_bestiary_clan_bridge_title",
    "eco_bestiary_create_boss",
    "eco_bestiary_create_monster",
    "eco_bestiary_desc",
    "eco_bestiary_desc_field",
    "eco_bestiary_difficulty_active",
    "eco_bestiary_difficulty_desc",
    "eco_bestiary_difficulty_title",
    "eco_bestiary_drop_add",
    "eco_bestiary_drop_bonus",
    "eco_bestiary_drop_chance",
    "eco_bestiary_drop_item",
    "eco_bestiary_drop_select",
    "eco_bestiary_drops_desc",
    "eco_bestiary_drops_empty",
    "eco_bestiary_drops_label",
    "eco_bestiary_drops_title",
    "eco_bestiary_emoji",
    "eco_bestiary_empty",
    "eco_bestiary_enabled_desc",
    "eco_bestiary_enabled_title",
    "eco_bestiary_export",
    "eco_bestiary_export_hint",
    "eco_bestiary_first_kill_desc",
    "eco_bestiary_first_kill_item",
    "eco_bestiary_first_kill_item_none",
    "eco_bestiary_first_kill_role",
    "eco_bestiary_first_kill_role_hint",
    "eco_bestiary_first_kill_role_none",
    "eco_bestiary_first_kill_title",
    "eco_bestiary_first_kill_title_reward",
    "eco_bestiary_import",
    "eco_bestiary_import_hint",
    "eco_bestiary_import_invalid",
    "eco_bestiary_import_confirm_apply",
    "eco_bestiary_is_boss_desc",
    "eco_bestiary_is_boss_title",
    "eco_bestiary_name",
    "eco_bestiary_name_locked",
    "eco_bestiary_no_drops",
    "eco_bestiary_respawn_hours",
    "eco_bestiary_title",
    "eco_bestiary_win_title",
    "eco_bestiary_win_title_hint",
    "eco_bestiary_xp_reward",
    "eco_bm_announce_channel",
    "eco_bm_announce_channel_label",
    "eco_bm_announce_channel_role",
    "eco_bm_announce_mode",
    "eco_bm_announce_role_label",
    "eco_bm_select_channel",
    "eco_bm_select_role",
    "eco_btn_cancel",
    "eco_btn_delete",
    "eco_btn_edit",
    "eco_btn_save",
    "eco_difficulty_advised",
    "eco_dungeon_boss_exclusive",
    "eco_dungeon_broken",
    "eco_dungeon_chest",
    "eco_dungeon_chest_empty",
    "eco_dungeon_chest_hint",
    "eco_dungeon_delete_btn",
    "eco_dungeon_desc",
    "eco_dungeon_empty",
    "eco_dungeon_enabled_desc",
    "eco_dungeon_enabled_title",
    "eco_dungeon_field_description",
    "eco_dungeon_field_name",
    "eco_dungeon_first_clear",
    "eco_dungeon_first_clear_hint",
    "eco_dungeon_first_clear_none",
    "eco_dungeon_first_clear_reset_btn",
    "eco_dungeon_first_clear_toggle_aria",
    "eco_dungeon_floor_add",
    "eco_dungeon_floor_down",
    "eco_dungeon_floor_remove",
    "eco_dungeon_floor_up",
    "eco_dungeon_floors_empty",
    "eco_dungeon_floors_hint",
    "eco_dungeon_new_btn",
    "eco_dungeon_no_boss",
    "eco_dungeon_title",
    "eco_dungeon_toggle_aria",
    "eco_events_add_choice",
    "eco_events_desc",
    "eco_events_disabled_hint",
    "eco_events_effects_hint",
    "eco_events_empty",
    "eco_events_field_choice_text",
    "eco_events_field_coins",
    "eco_events_field_description",
    "eco_events_field_hp",
    "eco_events_field_min_level",
    "eco_events_field_reward_title",
    "eco_events_field_title",
    "eco_events_new_btn",
    "eco_events_remove_choice",
    "eco_events_title",
    "eco_events_title_locked_hint",
    "eco_events_toggle_aria",
    "eco_fish_desc",
    "eco_fish_enabled_desc",
    "eco_fish_enabled_title",
    "eco_fish_field_name",
    "eco_fish_field_rarity",
    "eco_fish_new_btn",
    "eco_fish_rarity_empty",
    "eco_fish_reward_custom",
    "eco_fish_reward_default",
    "eco_fish_reward_item",
    "eco_fish_reward_item_none",
    "eco_fish_reward_modal_hint",
    "eco_fish_reward_none",
    "eco_fish_reward_reset_btn",
    "eco_fish_reward_reset_confirm",
    "eco_fish_reward_reset_confirm_desc",
    "eco_fish_reward_role",
    "eco_fish_reward_role_none",
    "eco_fish_reward_title",
    "eco_fish_rewards_desc",
    "eco_fish_rewards_title",
    "eco_fish_title",
    "eco_fish_toggle_aria",
    "eco_guilds_desc",
    "eco_guilds_dissolve_btn",
    "eco_guilds_empty",
    "eco_guilds_field_description",
    "eco_guilds_field_emoji",
    "eco_guilds_field_name",
    "eco_guilds_field_owner",
    "eco_guilds_hide_details",
    "eco_guilds_kick_btn",
    "eco_guilds_members_title",
    "eco_guilds_modal_edit",
    "eco_guilds_search_ph",
    "eco_guilds_show_details",
    "eco_guilds_title",
    "eco_guilds_village_empty",
    "eco_guilds_village_title",
    "eco_inventory_quantity",
    "eco_item_emoji",
    "eco_paused_action",
    "eco_paused_desc",
    "eco_paused_title",
    "eco_public_page",
    "eco_public_page_copy",
    "eco_public_page_hint",
    "eco_quest_create",
    "eco_quest_enabled_desc",
    "eco_quest_objective",
    "eco_quest_repeatable_off_desc",
    "eco_quest_repeatable_on_desc",
    "eco_quest_repeatable_title",
    "eco_quest_rewards_bridge_hint",
    "eco_quest_rewards_member_hint",
    "eco_quest_rewards_team_hint",
    "eco_quest_target",
    "eco_quest_team_unavailable",
    "eco_quest_window",
    "eco_quest_window_hint",
    "eco_quests_clans_off",
    "eco_quests_desc",
    "eco_quests_empty",
    "eco_quests_title",
    "eco_raid_announce_hint",
    "eco_raid_announce_none",
    "eco_raid_announce_title",
    "eco_raid_auto_desc",
    "eco_raid_auto_title",
    "eco_raid_balance_title",
    "eco_raid_boss_choice",
    "eco_raid_boss_create",
    "eco_raid_bosses_desc",
    "eco_raid_bosses_title",
    "eco_raid_desc",
    "eco_raid_enabled_desc",
    "eco_raid_health_preview",
    "eco_raid_history_title",
    "eco_raid_live_no_team",
    "eco_raid_mode_recommended",
    "eco_raid_no_boss",
    "eco_raid_no_spell",
    "eco_raid_recap_strikers",
    "eco_raid_recap_teams",
    "eco_raid_restore",
    "eco_raid_restore_hint",
    "eco_raid_reward_guild_xp",
    "eco_raid_reward_guild_xp_hint",
    "eco_raid_reward_points",
    "eco_raid_reward_points_hint",
    "eco_raid_rewards_hint",
    "eco_raid_rewards_title",
    "eco_raid_spells_desc",
    "eco_raid_spells_label",
    "eco_raid_spells_title",
    "eco_raid_start_unsaved",
    "eco_raid_start",
    "eco_raid_team_mode_title",
    "eco_raid_title",
    "eco_raid_toggle_desc",
    "eco_raid_toggle_title",
    "eco_raid_weekday",
    "eco_raid_window_title",
    "eco_recipe_add_material",
    "eco_recipe_coin_cost",
    "eco_recipe_level",
    "eco_recipe_material_required",
    "eco_recipe_material_select",
    "eco_recipe_materials",
    "eco_recipe_new",
    "eco_recipe_result",
    "eco_recipe_result_required",
    "eco_recipe_shipped",
    "eco_recipe_shipped_hint",
    "eco_recipes_desc",
    "eco_recipes_empty",
    "eco_recipes_title",
    "eco_stats_effects",
    "eco_title_bonuses",
    "eco_title_bonuses_hint",
    "eco_title_color",
    "eco_title_create",
    "eco_title_grant",
    "eco_title_grant_placeholder",
    "eco_title_name",
    "eco_title_no_bonus",
    "eco_title_revoke",
    "eco_titles_desc",
    "eco_titles_empty",
    "eco_titles_title",
    "eco_toast_missing_fields",
    "eco_toast_raid_announce_required",
    "eco_toast_raid_channel_required",
    "eco_toast_raid_role_required",
    "eco_toast_raid_team_mode_off",
    "eco_xp",
    "fb_delete",
    "lot_public_copied",
    "lot_public_copy",
    "mp_module_off_title",
    "nav_modules",
    "rpg_page_desc",
    "rpg_page_title",
    "sea_load_error",
    "sea_retry",
];

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Recipes,
    Bestiary,
    Dungeons,
    Tower,
    Fishing,
    Raid,
    Quests,
    Titles,
    Adventures,
    Guilds,
}

impl Tab {
    const ALL: [Self; 10] = [
        Self::Recipes,
        Self::Bestiary,
        Self::Dungeons,
        Self::Tower,
        Self::Fishing,
        Self::Raid,
        Self::Quests,
        Self::Titles,
        Self::Adventures,
        Self::Guilds,
    ];

    /// As the Svelte dashboard names it in its address.
    fn path(self) -> &'static str {
        match self {
            Self::Recipes => PATH,
            Self::Bestiary => "/rpg/bestiaire",
            Self::Dungeons => "/rpg/donjons",
            Self::Tower => "/rpg/tour",
            Self::Fishing => "/rpg/peche",
            Self::Raid => "/rpg/raid",
            Self::Quests => "/rpg/quetes",
            Self::Titles => "/rpg/titres",
            Self::Adventures => "/rpg/aventures",
            Self::Guilds => "/rpg/guildes",
        }
    }

    fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Recipes => ("eco_tab_recipes", "wrench"),
            Self::Bestiary => ("eco_tab_bestiary", "ghost"),
            Self::Dungeons => ("eco_tab_dungeons", "door-open"),
            Self::Tower => ("eco_tab_tower", "building"),
            Self::Fishing => ("eco_tab_fish", "fish"),
            Self::Raid => ("eco_tab_raid", "crown"),
            Self::Quests => ("eco_tab_quests", "list-checks"),
            Self::Titles => ("eco_tab_titles", "award"),
            Self::Adventures => ("eco_tab_events", "compass"),
            Self::Guilds => ("eco_tab_guilds", "shield"),
        }
    }

    fn at(segment: &str) -> Option<Self> {
        if segment.is_empty() || segment == "recettes" {
            return Some(Self::Recipes);
        }
        let is_there = |tab: &Self| tab.path().strip_prefix("/rpg/") == Some(segment);
        Self::ALL.into_iter().find(is_there)
    }
}

/// `/economy/config`, as the bot answers it.
#[derive(Deserialize)]
struct Saved {
    config: Config,
}

/// The settings of the economy the game depends on.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    /// Off, members neither earn nor spend, whatever the module says.
    enabled: bool,
    guilds_enabled: bool,
    /// The next two belong to the clans.
    #[serde(default)]
    clans_enabled: bool,
    #[serde(default)]
    clan_points_from_rpg: bool,
    currency_name: String,
    currency_emoji: String,
    /// The image itself, `data:image/…`.
    currency_icon: Option<String>,
    boss_difficulty: String,
    monster_difficulty: String,
    /// Who the teams are: the clans of the server, or the guilds of the game.
    raid_team_mode: String,
    #[serde(flatten)]
    raid: raid::Settings,
}

impl Config {
    fn is_by_guilds(&self) -> bool {
        self.raid_team_mode == quests::GUILD
    }

    fn has_teams(&self, are_guilds: bool) -> bool {
        if are_guilds {
            self.guilds_enabled
        } else {
            self.clans_enabled
        }
    }
}

#[derive(Default, Deserialize)]
pub struct Asked {
    /// What is being written.
    edit: Option<String>,
    /// `boss` or `monster` in the bestiary.
    new: Option<String>,
    /// The creatures listed.
    kind: Option<String>,
    /// The series of fish whose reward is being written.
    reward: Option<String>,
    /// The guilds looked for.
    q: Option<String>,
    /// `clan`: the tower of the clans.
    mode: Option<String>,
    /// The section of the tower.
    view: Option<String>,
    /// The part of that section.
    part: Option<String>,
}

impl Asked {
    /// Without what it opens: the list it was opened from.
    fn closed(self) -> Self {
        Self {
            edit: None,
            new: None,
            reward: None,
            ..self
        }
    }

    /// What follows the `?` of the address of that list.
    fn search(&self) -> String {
        [
            ("kind", &self.kind),
            ("q", &self.q),
            ("mode", &self.mode),
            ("view", &self.view),
            ("part", &self.part),
        ]
        .into_iter()
        .filter_map(|(name, value)| {
            let value = urlencoding::encode(value.as_deref()?);
            Some(format!("{name}={value}"))
        })
        .collect::<Vec<_>>()
        .join("&")
    }
}

/// What `pages/dashboard/economy/_rpg_content.html` shows.
#[derive(Serialize)]
struct RpgPage {
    is_off: bool,
    modules: String,
    /// Of the open tab.
    address: String,
    /// The same with what is listed, once a form is closed.
    closes_to: String,
    /// Of the first tab: those of the changes start with it.
    home: String,
    may_manage: bool,
    tabs: Vec<PageTab>,
    /// What members see without the dashboard.
    public_page: String,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    /// Those the fields pick from, once for the whole page.
    emojis: Option<Emojis>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    is_paused: bool,
    currency: Currency,
    currency_icon: Option<String>,
    /// One thing at a time.
    shown: Shown,
}

/// `None` when the bot doesn't answer.
#[derive(Serialize)]
#[serde(tag = "kind", content = "content", rename_all = "snake_case")]
enum Shown {
    Recipes(Option<Box<RecipesTab>>),
    Bestiary(Option<Box<BestiaryTab>>),
    Dungeons(Option<Box<DungeonsTab>>),
    Tower(Option<Box<TowerTab>>),
    Fishing(Option<Box<FishingTab>>),
    Raid(Option<Box<RaidTab>>),
    Quests(Option<Box<QuestsTab>>),
    Titles(Option<Box<TitlesTab>>),
    Adventures(Option<Box<AdventuresTab>>),
    Guilds(Option<Box<GuildsTab>>),
}

/// What every tab needs to be written.
struct Known<'a> {
    visit: &'a Visit,
    config: &'a Config,
    asked: &'a Asked,
    address: &'a str,
    /// Of the first tab: those of the changes start with it.
    home: &'a str,
    /// For what the bot works out, and for its files.
    api: &'a str,
    may_manage: bool,
    /// Whether the member may see the files of the others.
    shows_files: bool,
    zone: Tz,
}

impl Known<'_> {
    /// Where a form gets one more line; `edited`: what the form is about.
    fn adds(&self, what: &str, edited: Option<&str>) -> String {
        let opened = edited.map_or_else(
            || "new=1".to_owned(),
            |id| format!("edit={}", urlencoding::encode(id)),
        );
        format!("{}/{what}/line?{opened}", self.home)
    }

    /// The open tab with what it lists, and the form of `edited` over it.
    fn opens(&self, edited: &str) -> String {
        let search = self.asked.search();
        let kept = if search.is_empty() { "" } else { "&" };
        format!("{}?{search}{kept}edit={edited}", self.address)
    }

    fn coins_label(&self) -> String {
        text_with(
            "eco_bestiary_coin_reward",
            &[("currency", &self.config.currency_name)],
        )
    }
}

#[derive(Deserialize)]
pub struct Segment {
    tab: Option<String>,
}

pub async fn rpg(
    Extension(engine): Extension<AEngine>,
    segment: Result<Path<Segment>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let segment = segment.ok().and_then(|Path(Segment { tab })| tab);
    let Query(asked) = asked.unwrap_or_default();
    show(
        &engine,
        &visit,
        request,
        &segment.unwrap_or_default(),
        asked,
    )
    .await
}

/// The tab `name`, empty for the first one: the whole page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    name: &str,
    asked: Asked,
) -> Result<Response, Failure> {
    let Some(tab) = Tab::at(name) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (shell, content) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_config(visit),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let content = match content {
        None => None,
        Some(config) => {
            let shown = open(engine, visit, tab, &asked, &config, &state).await?;
            Some(Content {
                is_paused: !config.enabled,
                currency: Currency::of(
                    &config.currency_name,
                    &config.currency_emoji,
                    config.currency_icon.is_some(),
                ),
                currency_icon: config.currency_icon,
                shown,
            })
        }
    };
    let may_manage = may_manage(visit, &state);
    let is_whole = !is_from_htmx(&request.headers);
    let page = RpgPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        may_manage,
        tabs: tabs(id, tab),
        public_page: format!("{}/{id}/clan-rpg", SETTINGS.dashboard_url),
        closes_to: match asked.search() {
            search if search.is_empty() => link_to(id, tab.path()),
            search => format!("{}?{search}", link_to(id, tab.path())),
        },
        address: link_to(id, tab.path()),
        home: link_to(id, PATH),
        content,
        emojis: (is_whole && may_manage).then(|| Emojis::of(id)),
        text: texts(TEXTS),
    };
    let (template, shell) = if is_whole {
        (TEMPLATE, Some(&shell))
    } else {
        (PART, None)
    };
    Ok(render_page(request, template, shell, "rpg", &page))
}

async fn read_config(visit: &Visit) -> Option<Config> {
    let saved = economy::settings::read(visit.engine(), visit.member.clone());
    let Saved { config } = read_answer(saved).await?;
    Some(config)
}

fn may_manage(visit: &Visit, state: &Overview) -> bool {
    visit.member.access.can_manage_settings() || state.may_configure(MODULE)
}

/// What `tab` holds, and what the address opens of it.
async fn open(
    engine: &AEngine,
    visit: &Visit,
    tab: Tab,
    asked: &Asked,
    config: &Config,
    state: &Overview,
) -> Result<Shown, Failure> {
    let id = visit.guild_id();
    let known = Known {
        visit,
        config,
        asked,
        address: &link_to(id, tab.path()),
        home: &link_to(id, PATH),
        api: &format!("/api/dashboard/guilds/{id}/economy"),
        may_manage: may_manage(visit, state),
        shows_files: state.may_view("members"),
        zone: visit.timezone(engine).await?,
    };
    Ok(shown(tab, &known).await)
}

async fn shown(tab: Tab, known: &Known<'_>) -> Shown {
    match tab {
        Tab::Bestiary => Shown::Bestiary(BestiaryTab::of(known).await.map(Box::new)),
        Tab::Dungeons => Shown::Dungeons(DungeonsTab::of(known).await.map(Box::new)),
        Tab::Tower => Shown::Tower(TowerTab::of(known).await.map(Box::new)),
        Tab::Fishing => Shown::Fishing(FishingTab::of(known).await.map(Box::new)),
        Tab::Raid => Shown::Raid(RaidTab::of(known).await.map(Box::new)),
        Tab::Quests => Shown::Quests(QuestsTab::of(known).await.map(Box::new)),
        Tab::Titles => Shown::Titles(TitlesTab::of(known).await.map(Box::new)),
        Tab::Adventures => Shown::Adventures(AdventuresTab::of(known).await.map(Box::new)),
        Tab::Guilds => Shown::Guilds(GuildsTab::of(known).await.map(Box::new)),
        Tab::Recipes => Shown::Recipes(RecipesTab::of(known).await.map(Box::new)),
    }
}

fn tabs(guild_id: &str, open: Tab) -> Vec<PageTab> {
    Tab::ALL
        .into_iter()
        .map(|tab| {
            let (label, icon) = tab.label();
            PageTab {
                label: text(label),
                icon,
                href: link_to(guild_id, tab.path()),
                active: tab == open,
            }
        })
        .collect()
}
