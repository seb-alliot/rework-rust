//! `/dashboard/{guild_id}/economy`: the currency of the server, the items of
//! its game, its shop, its black market and its players, each at its address.
mod answer;
mod black_market;
mod items;
mod players;
pub mod quick_setup;
mod settings;
mod shop;
pub mod shop_writes;
pub mod writes;

use runique::{
    axum::{
        extract::rejection::{PathRejection, QueryRejection},
        response::Redirect,
    },
    http::request::Request as Page,
    prelude::*,
};

use self::{
    answer::Config, black_market::BlackMarket, items::ItemsTab, players::PlayersTab,
    settings::Settings, shop::ShopTab,
};
use crate::common::response::Failure;
use crate::guild::economy;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    economy::{currency::Currency, game_items::Items},
    layout::page_frame,
    shared::{
        emojis::Emojis,
        form_choices,
        htmx_forms::is_from_htmx,
        measures::PageTab,
        member_visit::{Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, text, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/economy/server_economy.html";
/// What the tabs and the forms change, for htmx.
const PART: &str = "pages/dashboard/economy/_server_economy_content.html";
const PATH: &str = "/economy";
/// The module, and the section of the dashboard.
const MODULE: &str = "economy";

/// They were tabs of this page: old links still lead to them.
const GAME_TABS: [&str; 10] = [
    "recettes",
    "bestiaire",
    "donjons",
    "tour",
    "peche",
    "raid",
    "quetes",
    "titres",
    "aventures",
    "guildes",
];

const TEXTS: &[&str] = &[
    "audit_next",
    "audit_previous",
    "common_cancel",
    "common_close",
    "common_delete",
    "common_reason_no_changes",
    "common_reason_no_permission",
    "common_save",
    "common_search",
    "da_description",
    "eco_activation_title",
    "eco_adv_cd",
    "eco_atk_bonus",
    "eco_bestiary_difficulty_active",
    "eco_bm_announce_channel_label",
    "eco_bm_announce_mode",
    "eco_bm_announce_role_label",
    "eco_bm_announce_title",
    "eco_bm_desc",
    "eco_bm_discount_max",
    "eco_bm_discount_min",
    "eco_bm_duration",
    "eco_bm_duration_hint",
    "eco_bm_interval",
    "eco_bm_interval_hint",
    "eco_bm_max_quantity",
    "eco_bm_offer_count",
    "eco_bm_offers_title",
    "eco_bm_requires_shop",
    "eco_bm_rhythm_title",
    "eco_bm_select_channel",
    "eco_bm_select_role",
    "eco_bm_title",
    "eco_bm_toggle_desc",
    "eco_bm_toggle_title",
    "eco_boss_cd",
    "eco_boss_cd_hint",
    "eco_btn_cancel",
    "eco_btn_edit",
    "eco_btn_save",
    "eco_change_icon",
    "eco_col_actions",
    "eco_col_balance",
    "eco_col_hp_energy",
    "eco_col_location_guild",
    "eco_col_player",
    "eco_col_rank",
    "eco_col_stats_gear",
    "eco_confirm_delete_btn",
    "eco_cooldown_presets_label",
    "eco_create_item_btn",
    "eco_currency_emoji",
    "eco_currency_icon",
    "eco_currency_icon_alt",
    "eco_currency_name",
    "eco_daily_cd",
    "eco_daily_desc",
    "eco_daily_max",
    "eco_daily_min",
    "eco_daily_title",
    "eco_def_bonus",
    "eco_delete_item_confirm",
    "eco_energy_heal",
    "eco_energy_recovery",
    "eco_fight_cd",
    "eco_fight_cd_hint",
    "eco_fight_timers_desc",
    "eco_fight_timers_title",
    "eco_first_kill_announce_desc",
    "eco_first_kill_announce_title",
    "eco_gambling_all_aria",
    "eco_gambling_desc",
    "eco_gambling_title",
    "eco_global_readonly",
    "eco_guilds_toggle_desc",
    "eco_guilds_toggle_title",
    "eco_hp_bonus",
    "eco_hp_heal",
    "eco_hunt_cd",
    "eco_hunt_cd_hint",
    "eco_hunt_energy",
    "eco_hunt_energy_hint",
    "eco_icon_hint",
    "eco_inventory_btn",
    "eco_inventory_empty",
    "eco_inventory_equipped",
    "eco_inventory_grant_btn",
    "eco_inventory_grant_placeholder",
    "eco_inventory_grant_title",
    "eco_inventory_quantity",
    "eco_inventory_remove_all",
    "eco_inventory_remove_btn",
    "eco_item_black_market_desc",
    "eco_item_black_market_title",
    "eco_item_clan_points_bridge_off",
    "eco_item_clan_points_reward",
    "eco_item_desc",
    "eco_item_emoji",
    "eco_item_enchant",
    "eco_item_enchant_none",
    "eco_item_enchant_required",
    "eco_item_enchant_tier",
    "eco_item_level_required",
    "eco_item_level_xp_reward",
    "eco_item_module_locked_warning",
    "eco_item_module_rewards_desc",
    "eco_item_name",
    "eco_item_purchasable",
    "eco_item_purchasable_hint",
    "eco_item_raid_assaults",
    "eco_item_rarity",
    "eco_item_salvageable_desc",
    "eco_item_salvageable_title",
    "eco_item_type",
    "eco_limits_desc",
    "eco_limits_title",
    "eco_market_tax",
    "eco_market_tax_hint",
    "eco_max_bet",
    "eco_max_bet_hint",
    "eco_max_daily_bets",
    "eco_max_daily_bets_hint",
    "eco_max_energy",
    "eco_max_transfer",
    "eco_max_transfer_hint",
    "eco_no_attrs_needed",
    "eco_no_icon",
    "eco_no_items",
    "eco_no_players",
    "eco_page_desc",
    "eco_page_title",
    "eco_pause_action",
    "eco_pause_desc",
    "eco_pause_title",
    "eco_paused_action",
    "eco_paused_desc",
    "eco_paused_title",
    "eco_player_base_stats_hint",
    "eco_players_reset_all_btn",
    "eco_players_reset_all_hint",
    "eco_players_title",
    "eco_quick_setup_title",
    "eco_reset_modal_title",
    "eco_reset_section_desc",
    "eco_reset_section_title",
    "eco_reward_range_label",
    "eco_rewards_desc",
    "eco_rewards_title",
    "eco_rpg_channels_desc",
    "eco_rpg_channels_diverged",
    "eco_rpg_channels_title",
    "eco_rpg_toggle_desc",
    "eco_rpg_toggle_title",
    "eco_search_players_ph",
    "eco_settings_title",
    "eco_shop_difficulty_desc",
    "eco_shop_difficulty_scope_hint",
    "eco_shop_difficulty_title",
    "eco_shop_title",
    "eco_shop_toggle_desc",
    "eco_shop_toggle_title",
    "eco_spd_bonus",
    "eco_stats_effects",
    "eco_tab_items",
    "eco_toast_bm_channel_required",
    "eco_toast_bm_discount_invalid",
    "eco_toast_bm_role_required",
    "eco_toast_daily_invalid",
    "eco_toast_first_kill_channel_required",
    "eco_toast_work_invalid",
    "eco_transfer_cd",
    "eco_upload_icon",
    "eco_work_cd",
    "eco_work_desc",
    "eco_work_level_bonus",
    "eco_work_level_bonus_hint",
    "eco_work_max",
    "eco_work_min",
    "eco_work_title",
    "eco_work_xp",
    "mp_module_off_title",
    "nav_modules",
    "sea_load_error",
    "sea_retry",
    "ste_move_down",
    "ste_move_up",
    "ste_shop_approval_channel",
    "ste_shop_approval_channel_hint",
    "ste_shop_approve",
    "ste_shop_category",
    "ste_shop_category_hint",
    "ste_shop_code",
    "ste_shop_code_add",
    "ste_shop_code_edit",
    "ste_shop_code_expires",
    "ste_shop_code_hint",
    "ste_shop_code_kind",
    "ste_shop_code_max_uses",
    "ste_shop_code_once",
    "ste_shop_code_scope",
    "ste_shop_code_scope_hint",
    "ste_shop_code_value",
    "ste_shop_codes_desc",
    "ste_shop_codes_empty",
    "ste_shop_codes_title",
    "ste_shop_description",
    "ste_shop_duration_days",
    "ste_shop_duration_hint",
    "ste_shop_giftable",
    "ste_shop_grace_days",
    "ste_shop_grace_days_hint",
    "ste_shop_image",
    "ste_shop_item",
    "ste_shop_kind",
    "ste_shop_log_channel",
    "ste_shop_log_channel_hint",
    "ste_shop_min_level",
    "ste_shop_name",
    "ste_shop_offer_add",
    "ste_shop_offer_disabled_instead",
    "ste_shop_offer_edit",
    "ste_shop_offer_enabled",
    "ste_shop_offers_desc",
    "ste_shop_offers_empty",
    "ste_shop_offers_empty_cta",
    "ste_shop_offers_empty_desc",
    "ste_shop_offers_title",
    "ste_shop_open",
    "ste_shop_open_desc",
    "ste_shop_pending_desc",
    "ste_shop_per_member",
    "ste_shop_period_days",
    "ste_shop_quantity",
    "ste_shop_recent_empty",
    "ste_shop_recent_title",
    "ste_shop_refuse",
    "ste_shop_refuse_reason",
    "ste_shop_refuse_title",
    "ste_shop_required_roles",
    "ste_shop_required_roles_hint",
    "ste_shop_requires_approval",
    "ste_shop_role",
    "ste_shop_role_hint",
    "ste_shop_role_unassignable",
    "ste_shop_rules",
    "ste_shop_settings_title",
    "ste_shop_stock",
    "ste_shop_unlimited_hint",
    "ste_shop_web_accent",
    "ste_shop_web_banner",
    "ste_shop_web_css",
    "ste_shop_web_css_hint",
    "ste_shop_web_desc",
    "ste_shop_web_description_ph",
    "ste_shop_web_enable",
    "ste_shop_web_name",
    "ste_shop_web_name_ph",
    "ste_shop_web_title",
    "ste_shop_xp_amount",
    "ts_open",
];

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Settings,
    Items,
    Shop,
    BlackMarket,
    Players,
}

impl Asked {
    /// Without what it opens: the list it was opened from.
    fn closed(self) -> Self {
        Self {
            kind: self.kind,
            q: self.q,
            page: self.page,
            ..Self::default()
        }
    }

    /// What follows the `?` of the address of the list.
    fn search(&self) -> String {
        if let Some(kind) = &self.kind {
            return format!("kind={}", urlencoding::encode(kind));
        }
        players::search_of(
            self.q.as_deref().unwrap_or_default(),
            self.page.unwrap_or(1),
        )
    }
}

impl Tab {
    const ALL: [Self; 5] = [
        Self::Settings,
        Self::Items,
        Self::Shop,
        Self::BlackMarket,
        Self::Players,
    ];

    /// As the Svelte dashboard names it in its address.
    fn path(self) -> &'static str {
        match self {
            Self::Settings => PATH,
            Self::Items => "/economy/items",
            Self::Shop => "/economy/boutique",
            Self::BlackMarket => "/economy/blackmarket",
            Self::Players => "/economy/players",
        }
    }

    fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Settings => ("eco_tab_config", "settings"),
            Self::Items => ("eco_tab_items", "package"),
            Self::Shop => ("eco_tab_shop", "shopping-bag"),
            Self::BlackMarket => ("eco_tab_blackmarket", "moon"),
            Self::Players => ("eco_tab_players", "users"),
        }
    }

    fn at(segment: &str) -> Option<Self> {
        if matches!(segment, "" | "config") {
            return Some(Self::Settings);
        }
        let is_there = |tab: &Self| tab.path().strip_prefix("/economy/") == Some(segment);
        Self::ALL.into_iter().find(is_there)
    }
}

#[derive(Default, Deserialize)]
pub struct Asked {
    /// The item or the player being written.
    edit: Option<String>,
    new: Option<String>,
    /// The kind of items listed.
    kind: Option<String>,
    /// The players looked for.
    q: Option<String>,
    page: Option<usize>,
    /// The player whose inventory is open.
    bag: Option<String>,
    /// The offer and the code being written, `new` for one more.
    offer: Option<String>,
    code: Option<String>,
}

/// What `pages/dashboard/economy/server_economy.html` shows.
#[derive(Serialize)]
struct EconomyPage {
    is_off: bool,
    modules: String,
    quick_setup: String,
    /// Of the open tab.
    address: String,
    /// Of the page, under which its forms are sent.
    home: String,
    may_manage: bool,
    tabs: Vec<PageTab>,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    /// For the whole page only: its panel stays when a tab changes.
    emojis: Option<Emojis>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    config: Config,
    currency: Currency,
    /// One thing at a time.
    shown: Shown,
}

#[derive(Serialize)]
#[serde(tag = "kind", content = "content", rename_all = "snake_case")]
enum Shown {
    Settings(Box<Settings>),
    Items(Box<ItemsTab>),
    /// `None` when the bot doesn't answer, or refuses.
    Shop(Option<Box<ShopTab>>),
    BlackMarket(Box<BlackMarket>),
    Players(Box<PlayersTab>),
}

/// What every tab needs to be written.
struct Known<'a> {
    visit: &'a Visit,
    config: &'a Config,
    asked: &'a Asked,
    address: &'a str,
    home: &'a str,
    may_manage: bool,
}

impl Known<'_> {
    /// The address of the open tab with what it lists, and `opens`: `edit=…`, or nothing.
    fn listing(&self, opens: &str) -> String {
        let search = self.asked.search();
        let search = [search.as_str(), opens];
        let search: Vec<_> = search.into_iter().filter(|part| !part.is_empty()).collect();
        if search.is_empty() {
            self.address.to_owned()
        } else {
            format!("{}?{}", self.address, search.join("&"))
        }
    }
}

#[derive(Deserialize)]
pub struct Segment {
    tab: Option<String>,
}

pub async fn economy(
    Extension(engine): Extension<AEngine>,
    segment: Result<Path<Segment>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let segment = segment.ok().and_then(|Path(Segment { tab })| tab);
    let segment = segment.unwrap_or_default();
    if GAME_TABS.contains(&segment.as_str()) {
        let game = link_to(visit.guild_id(), &format!("/rpg/{segment}"));
        return Ok(Redirect::to(&game).into_response());
    }
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, &segment, asked).await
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
    let (shell, config) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<answer::Saved>(economy::settings::read(
            visit.engine(),
            visit.member.clone()
        )),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let address = link_to(id, tab.path());
    let home = link_to(id, PATH);
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let content = match config {
        None => None,
        Some(answer::Saved { config }) => {
            let known = Known {
                visit,
                config: &config,
                asked: &asked,
                address: &address,
                home: &home,
                may_manage,
            };
            let shown = match tab {
                Tab::Settings => Shown::Settings(Box::new(Settings::of(&known).await)),
                Tab::Items => {
                    let items = read_answer::<Items>(economy::items::read(
                        visit.engine(),
                        visit.member.clone(),
                    ))
                    .await;
                    Shown::Items(Box::new(ItemsTab::of(&known, items)))
                }
                Tab::Shop => {
                    let zone = visit.timezone(engine).await?;
                    Shown::Shop(ShopTab::of(&known, zone).await.map(Box::new))
                }
                Tab::BlackMarket => {
                    let (channels, roles) = tokio::join!(
                        form_choices::writable_channels(visit),
                        form_choices::roles(visit),
                    );
                    Shown::BlackMarket(Box::new(BlackMarket::of(
                        &config,
                        channels.unwrap_or_default(),
                        roles.unwrap_or_default(),
                    )))
                }
                Tab::Players => {
                    let shows_files = state.may_view("members");
                    Shown::Players(Box::new(PlayersTab::of(&known, shows_files).await))
                }
            };
            Some(Content {
                currency: Currency::of(
                    &config.currency_name,
                    &config.currency_emoji,
                    config.currency_icon.is_some(),
                ),
                config,
                shown,
            })
        }
    };
    let is_whole = !is_from_htmx(&request.headers);
    let page = EconomyPage {
        emojis: (is_whole && may_manage).then(|| Emojis::of(id)),
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        quick_setup: link_to(id, "/economy-setup"),
        may_manage,
        tabs: tabs(id, tab),
        address,
        home,
        content,
        text: texts(TEXTS),
    };
    let (template, shell) = if is_whole {
        (TEMPLATE, Some(&shell))
    } else {
        (PART, None)
    };
    Ok(render_page(request, template, shell, "economy", &page))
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

/// What the fields of the emoji picker need.
fn emojis(known: &Known) -> Option<Emojis> {
    known.may_manage.then(|| Emojis::of(known.visit.guild_id()))
}
