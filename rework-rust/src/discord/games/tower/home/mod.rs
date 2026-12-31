//! `/tower`: the first screen of the Tower, and the way to each of its other screens
//! (`rpgTowerPanel.ts`).
mod clan_week;
pub(crate) mod current;
pub(crate) mod daily;
pub mod look;
pub mod pictures;
mod profile;
pub mod sheet;

pub use self::clan_week::milestones as clan_milestones;

use runique::prelude::tokio;

use self::{
    look::{TowerLook, on_their_clock},
    sheet::Sheet,
};
use crate::{climb, guide, rankings, shop};
use base_discord::requests::messages::components::{Button, Component, Style};
use discord_game_screens::{Panel, Route, Rpg, Screen, Seat, Tower, View, icons::colors};
use discord_shared::{
    checks::failures::Failed,
    sending::calls::{CommandCall, ComponentCall},
};
use guild_economy::tower::{
    climbs::{Climbing, Found, PlayedTower, clan_week::ClanWeek, day_of},
    settings::TowerRules,
};
use guild_progression::{players::Playing, refusals::Stopped};

const HOME: &str = "home";

/// `/tower`.
pub async fn open(call: &CommandCall) -> Result<(), Failed> {
    // Bot: nothing was answered before the screen was drawn, picture included.
    call.answer_later().await?;
    let Some(seat) = Seat::of_command(call).await? else {
        return Ok(());
    };
    seat.conclude(HomeScreen.show(&seat).await).await
}

/// Any button of the Tower, for its owner only.
pub async fn press(call: &ComponentCall) -> Result<(), Failed> {
    let Some(route) = Tower::owned(call, &call.custom_id).await? else {
        return Ok(());
    };
    call.update_later().await?;
    let Some(seat) = Seat::of(call).await? else {
        return Ok(());
    };
    seat.conclude(go(&seat, &route).await).await
}

async fn go(seat: &Seat<'_>, route: &Route<'_>) -> Result<(), Failed> {
    if route.action == HOME {
        return HomeScreen.show(seat).await;
    }
    let _is_known = climb::pressed(seat, route).await?
        || shop::pressed(seat, route).await?
        || guide::pressed(seat, route).await?
        || rankings::pressed(seat, route).await?;
    Ok(())
}

/// What the player is worth in the Tower, what they would enter with, and the climbs open
/// today.
pub struct HomeScreen;

impl Screen for HomeScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let db = seat.db();
        let tower = PlayedTower::of_server(db, seat.guild_id()).await?;
        let rules = tower.rules();
        if !tower.is_open(seat.settings()) {
            return Ok(closed(seat, &rules));
        }
        // The climb first: one left idle is settled here, and the shards it brings are among
        // those read after.
        let (floor, expired) = match seat.climb().await? {
            Found::Nothing => (None, None),
            Found::UnderWay(climb) => (Some(climb.run.floor), None),
            Found::Expired(settled) => (None, Some(*settled)),
        };
        if let Some(record) = expired.as_ref().and_then(|settled| settled.record.as_ref()) {
            pictures::announce(db, record).await;
        }
        let (climber, entry, day, week) = tokio::try_join!(
            seat.climber(),
            seat.entry(&tower, false),
            day_of(db, seat.guild_id()),
            ClanWeek::of(seat),
        )?;

        let mut sheet = Sheet::new(colors::COMBAT);
        profile::about(seat, &tower, &mut sheet);
        let panel = profile::panel(seat, &climber, &rules);
        let looks = (rules.name, climber.best_floor, 0);
        sheet.picture(pictures::of_shaft(seat, looks, Some(panel)).await);
        sheet.separator();
        sheet.lines(&profile::climber_lines(seat, &climber, &rules));
        sheet.lines(&profile::entry_lines(seat, &entry, &rules));

        let mut rows = vec![main_row(seat, floor)];
        if rules.daily_enabled {
            let is_played = seat.has_played_today().await?;
            sheet.lines(&daily::lines(seat, &climber, day));
            rows.push(daily_row(seat, is_played, floor.is_some()));
        }
        // The tower of the clans only shows during its week.
        if let Some(week) = week {
            let is_played = week.is_played(seat).await?;
            sheet.lines(&clan_lines(seat, &week));
            rows.push(clan_row(seat, &week, is_played, floor.is_some()));
        }
        let view = sheet.into_view(rows);
        // Closed now, or before by the sweep while they were away.
        let settled = match expired {
            Some(settled) => Some(settled),
            None => seat.take_settlement().await?,
        };
        let Some(settled) = settled else {
            return Ok(view);
        };
        Ok(view.with_note(&seat.told(
            "tower_expired_note",
            &[
                ("minutes", &rules.idle_timeout_minutes),
                ("shards", &settled.shards),
                ("emoji", &seat.shard(&rules)),
            ],
        )))
    }
}

fn closed(seat: &Seat<'_>, rules: &TowerRules<'_>) -> View {
    let mut sheet = Sheet::new(colors::COMBAT);
    let told = seat.said("tower_refused_disabled");
    sheet.lines(&[seat.header(rules, ""), told]);
    let is_playable = seat.settings().rpg_enabled;
    sheet.into_view(
        is_playable
            .then(|| Rpg::home_row(seat))
            .into_iter()
            .collect(),
    )
}

/// A screen of the Tower from the first one.
fn way(seat: &Seat<'_>, style: Style, looks: (&str, &str), action: &str) -> Button {
    Tower::button(seat, style, looks, action, &[])
}

/// `floor` is where their climb is.
fn main_row(seat: &Seat<'_>, floor: Option<i32>) -> Component {
    let climb = match floor {
        Some(floor) => {
            let label = seat.told("tower_btn_resume", &[("floor", &floor)]);
            let door = seat.icon("rpgDoor");
            seat.labelled(Style::Success, (&door, &label), climb::RESUME, &[])
        }
        None => {
            let looks = ("rpgDoor", "tower_btn_enter");
            way(seat, Style::Success, looks, climb::ENTER)
        }
    };
    let shop = ("rpgShop", "tower_btn_shop");
    let guide = ("rpgMap", "tower_btn_guide");
    let mut buttons = vec![
        climb,
        Tower::button(seat, Style::Primary, shop, shop::SHOP, &["0"]),
        rankings::top_button(seat),
        Tower::button(seat, Style::Secondary, guide, guide::GUIDE, &["0"]),
    ];
    if seat.settings().rpg_enabled {
        buttons.push(Rpg::home_button(seat));
    }
    Component::buttons(buttons)
}

fn daily_row(seat: &Seat<'_>, is_played: bool, is_climbing: bool) -> Component {
    let label = if is_played {
        "tower_btn_daily_done"
    } else {
        "tower_btn_daily"
    };
    let enter = way(seat, Style::Success, ("rpgDaily", label), climb::DAILY);
    let top = ("trophy", "tower_btn_daily_top");
    Component::buttons(vec![
        enter.disabled(is_played || is_climbing),
        way(seat, Style::Secondary, top, rankings::DAILY_TOP),
    ])
}

fn clan_lines(seat: &Seat<'_>, week: &ClanWeek) -> Vec<String> {
    let trophy = seat.icon("trophy");
    let Some(clan) = &week.clan else {
        let told = seat.told("tower_home_clan_no_clan", &[("name", &week.name)]);
        return vec![format!("-# {trophy} {told}")];
    };
    let told = seat.told(
        "tower_home_clan_hint",
        &[
            ("name", &week.name),
            ("clan", &clan.name),
            ("end", &on_their_clock(week.event.ends_at)),
        ],
    );
    vec![
        format!("-# {trophy} {told}"),
        format!("-# {}", clan_milestones(seat, week)),
    ]
}

fn clan_row(seat: &Seat<'_>, week: &ClanWeek, is_played: bool, is_climbing: bool) -> Component {
    let label = if is_played {
        seat.said("tower_btn_clan_done")
    } else {
        seat.told("tower_btn_clan", &[("name", &week.name)])
    };
    let door = seat.icon("rpgDoor");
    let enter = seat.labelled(Style::Success, (&door, &label), climb::CLAN, &[]);
    Component::buttons(vec![
        enter.disabled(is_played || week.clan.is_none() || is_climbing),
        rankings::clan_button(seat, Style::Secondary),
    ])
}
