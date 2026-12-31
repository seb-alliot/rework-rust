//! The first screen of `/rpg`: the character of the player, and what leads everywhere else
//! (`buildHubView` of `rpgPanelService.ts`).
mod card;
mod gear;
mod menu;
mod payment;
pub mod routing;
mod sale;
mod sheet;
mod typed_amount;

pub use self::typed_amount::{AMOUNT, TypedAmount};

use twilight_model::user::User;

use self::sheet::Sheet;
use crate::{
    bag_screens::INVENTORY,
    fights::BOSSES,
    journeys::JOURNEY,
    shops::{BLACK_MARKET, SHOP},
};
use base_discord::requests::messages::components::{Button, Component, Style};
use discord_game_screens::{
    GameIcons, Panel, QuickDrinks, Rpg, Screen, Seat, View,
    icons::colors,
    potions::{Need, Origin},
};
use discord_tower::raids::attack::RAID;
use guild_adventures::{
    bestiary::tracked,
    black_market::{Market, market},
};
use guild_economy::raids::assaults::{are_on, open_raid};
use guild_progression::{
    players::{Member, Playing},
    refusals::Stopped,
};

/// Discord refuses the whole message for a longer row.
const MOST_IN_A_ROW: usize = 5;

pub struct HubScreen;

impl Screen for HubScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let Sheet {
            player,
            mut parts,
            picture,
        } = sheet::read(seat, seat, &seat.call.user).await?;
        let prey = tracked(seat, &player).await?;
        let is_market_open = matches!(market(seat).await?, Market::Open(_));
        let is_raid_open =
            are_on(seat.settings()) && open_raid(seat.db(), seat.data_id()).await?.is_some();
        let potions = seat.potions_row(Origin::Hub, Need::Any).await?;

        if let Some(prey) = &prey {
            let name = format!("{} {}", prey.emoji, prey.name);
            let told = seat.said_with("rpg_track_hub_note", &[("name", &name)]);
            parts.push(Component::text(format!(
                "-# {} {told}",
                seat.emojis.icon("rpgSpd")
            )));
        }
        let mut played = played(seat, prey.as_ref().map(|prey| prey.id.as_str()));
        let mut carried = played.split_off(MOST_IN_A_ROW);
        carried.extend(self::carried(seat, is_market_open, is_raid_open));
        Ok(View::of_parts(colors::HUB, parts)
            .with_picture(picture)
            .with_rows([Component::buttons(played)])
            .with_rows(
                carried
                    .chunks(MOST_IN_A_ROW)
                    .map(|row| Component::buttons(row.to_vec())),
            )
            .with_rows([menu::row(seat)])
            .with_rows(potions))
    }
}

/// The character of somebody else: to be looked at only.
pub struct OtherCharacter<'a>(pub &'a User);

impl Screen for OtherCharacter<'_> {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let user_id = self.0.id.to_string();
        let member = Member {
            engine: seat.engine(),
            guild_id: seat.guild_id(),
            user_id: &user_id,
            settings: seat.settings(),
        };
        let sheet = sheet::read(seat, &member, self.0).await?;
        Ok(View::of_parts(colors::HUB, sheet.parts).with_picture(sheet.picture))
    }
}

/// What is played, in the order it is most often done. The creature tracked comes beside
/// the fight at random, which it doesn't replace: the player chooses each time whether to
/// pay for it.
fn played(seat: &Seat<'_>, prey_id: Option<&str>) -> Vec<Button> {
    let button =
        |style, looks, action, rest: &[&str]| Rpg::button(seat, style, looks, action, rest);
    let mut played = vec![button(
        Style::Danger,
        ("rpgFight", "rpg_hub_btn_fight"),
        "fight",
        &[],
    )];
    played.extend(prey_id.map(|id| {
        let looks = ("rpgSpd", "rpg_track_hub_btn");
        button(Style::Danger, looks, "hunt", &[id])
    }));
    let boss = ("rpgBoss", "rpg_hub_btn_boss");
    let journey = ("rpgTravel", "rpg_hub_btn_travel");
    let daily = ("rpgDaily", "rpg_hub_btn_daily");
    let fish = ("rpgFish", "rpg_hub_btn_fish");
    played.extend([
        button(Style::Danger, boss, "nav", &[BOSSES]),
        button(Style::Primary, journey, "nav", &[JOURNEY]),
        button(Style::Success, daily, "daily", &[]),
        button(Style::Success, fish, "fish", &[]),
    ]);
    played
}

/// What is earned and what is carried. The black market and the raid only show while they
/// are open.
fn carried(seat: &Seat<'_>, is_market_open: bool, is_raid_open: bool) -> Vec<Button> {
    let leading = |style, looks, to| Rpg::button(seat, style, looks, "nav", &[to]);
    let work = ("coins", "rpg_hub_btn_work");
    let mut carried = vec![
        Rpg::button(seat, Style::Success, work, "work", &[]),
        leading(
            Style::Primary,
            ("rpgBag", "rpg_hub_btn_inventory"),
            INVENTORY,
        ),
        leading(Style::Primary, ("rpgShop", "rpg_hub_btn_shop"), SHOP),
        auction_house(seat),
    ];
    if is_market_open {
        let looks = ("rpgBlackMarket", "rpg_blackmarket_btn");
        carried.push(leading(Style::Danger, looks, BLACK_MARKET));
    }
    if is_raid_open {
        let looks = ("rpgRaid", "rpg_raid_panel_btn");
        carried.push(leading(Style::Danger, looks, RAID));
    }
    carried
}

/// The TypeScript bot draws the auction house and answers its buttons: this one is already
/// one of them.
fn auction_house(seat: &Seat<'_>) -> Button {
    let id = format!("mkt:view:{}:shop:all:0", seat.user_id());
    Button::new(Style::Primary, id, seat.said("rpg_hub_btn_market"))
        .with_emoji(&seat.emojis.icon("rpgShop"))
}
