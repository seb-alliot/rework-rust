//! The menu of the first screen: all that is visited, on a single row (`hubNavOptions` of
//! `rpgPanelService.ts`).
use super::{payment::PAY, sale::SELL};
use crate::{
    arena::ARENA,
    bestiary::BESTIARY,
    catalog::CATALOG,
    character::{CHARACTER, SKILL_TREE},
    dungeons::DUNGEONS,
    fishing::FISH_BOOK,
    goals::{CAMPAIGN, QUESTS},
    guilds::{DIRECTORY, GUILD, VILLAGE, WAR},
    staff::{ADMIN, Administers},
    workshop::{ALTAR, CRAFT, FORGE},
};
use base_discord::requests::messages::{
    components::Component,
    menus::{Asked, Choice, Menu},
};
use discord_game_screens::{GameIcons, GameText, Panel, Rpg, Seat};
use guild_progression::players::Playing;

/// What `rpg:` calls the menu.
pub(super) const MENU: &str = "navsel";
/// What `rpg:nav:` calls the first screen of the Tower.
pub(super) const TOWER: &str = "tower";

enum Look {
    /// One of the icons of the game.
    Icon(&'static str),
    Emoji(&'static str),
}
use Look::{Emoji, Icon};

/// Where a choice leads, the keys of its two texts, and its icon.
type Destination = (&'static str, &'static str, &'static str, Look);

#[rustfmt::skip]
const DESTINATIONS: [Destination; 20] = [
    (QUESTS, "rpg_hub_btn_quests", "rpg_hub_nav_quests_desc", Icon("rpgMap")),
    (CAMPAIGN, "rpg_hub_btn_campaign", "rpg_hub_nav_campaign_desc", Icon("rpgKey")),
    (DUNGEONS, "rpg_hub_btn_dungeon", "rpg_hub_nav_dungeon_desc", Emoji("🏰")),
    (TOWER, "rpg_hub_btn_tower", "rpg_hub_nav_tower_desc", Icon("rpgTower")),
    (CHARACTER, "rpg_hub_btn_character", "rpg_hub_nav_character_desc", Icon("rpgCharacter")),
    (SKILL_TREE, "rpg_hub_btn_skilltree", "rpg_hub_nav_skilltree_desc", Icon("rpgEnchant")),
    (CRAFT, "rpg_hub_btn_craft", "rpg_hub_nav_craft_desc", Icon("rpgCraft")),
    (FORGE, "rpg_hub_btn_forge", "rpg_hub_nav_forge_desc", Icon("rpgForge")),
    (ALTAR, "rpg_hub_btn_enchant", "rpg_hub_nav_enchant_desc", Icon("rpgEnchant")),
    (BESTIARY, "rpg_hub_btn_bestiary", "rpg_hub_nav_bestiary_desc", Icon("rpgBestiary")),
    (CATALOG, "rpg_hub_btn_itembook", "rpg_hub_nav_itembook_desc", Icon("rpgBag")),
    (FISH_BOOK, "rpg_hub_btn_fishbook", "rpg_hub_nav_fishbook_desc", Icon("rpgFish")),
    (GUILD, "rpg_hub_btn_guild", "rpg_hub_nav_guild_desc", Icon("rpgGuild")),
    (DIRECTORY, "rpg_hub_btn_guilds", "rpg_hub_nav_guilds_desc", Icon("rpgClan")),
    (VILLAGE, "rpg_hub_btn_village", "rpg_hub_nav_village_desc", Emoji("🏘️")),
    (ARENA, "rpg_hub_btn_arena", "rpg_hub_nav_arena_desc", Emoji("⚔️")),
    (WAR, "rpg_war_title", "rpg_hub_nav_war_desc", Icon("rpgWar")),
    (PAY, "rpg_hub_btn_pay", "rpg_hub_nav_pay_desc", Icon("rpgPay")),
    (SELL, "rpg_hub_btn_sell", "rpg_hub_nav_sell_desc", Icon("rpgSell")),
    (ADMIN, "rpg_hub_btn_admin", "rpg_hub_nav_admin_desc", Icon("settings")),
];

pub(super) fn row(seat: &Seat<'_>) -> Component {
    let settings = seat.settings();
    let is_admin = seat.call.is_admin();
    let is_open = |destination: &&Destination| match destination.0 {
        CAMPAIGN => settings.campaign_enabled,
        VILLAGE => settings.village_enabled,
        ARENA => settings.arena_enabled,
        ADMIN => is_admin,
        _ => true,
    };
    let choices = DESTINATIONS.iter().filter(is_open);
    let choices = choices.map(|(to, label, description, look)| Choice {
        label: seat.said(label),
        value: (*to).to_string(),
        description: seat.said(description).as_description(),
        emoji: match look {
            Icon(name) => seat.emojis.icon(name).as_emoji(),
            Emoji(emoji) => emoji.as_emoji(),
        },
        is_chosen: false,
    });
    let asked = Asked::one(
        Rpg::id(seat, MENU, &[]),
        seat.said("rpg_hub_nav_placeholder"),
    );
    Component::menu(Menu::of_choices(asked, choices.collect()))
}
