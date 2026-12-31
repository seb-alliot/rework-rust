//! Who climbed the highest: this season, today, and among the clans.
use runique::prelude::tokio;

use crate::home::{
    clan_milestones, daily,
    look::{TowerLook, on_their_clock},
    sheet::Sheet,
};
use base_discord::requests::messages::components::{Button, Style};
use base_writing::discord_text::without_format;
use discord_game_screens::{Panel, Route, Screen, Seat, Tower, View, icons::colors};
use discord_shared::checks::failures::Failed;
use guild_economy::tower::{
    clan::standings,
    climbs::{Climbing, PlayedTower, clan_week::ClanWeek, day_of},
    rankings::{daily_ranking, ranking},
};
use guild_progression::{clans, players::Playing, refusals::Stopped};
use guild_rpg::tower::numbers::daily::PODIUM;

const TOP: &str = "top";
pub const DAILY_TOP: &str = "dtop";
pub const CLAN_TOP: &str = "ctop";

const CLANS_SHOWN: usize = 15;

/// `false` for a button that isn't about a ranking.
pub async fn pressed(seat: &Seat<'_>, route: &Route<'_>) -> Result<bool, Failed> {
    match route.action {
        TOP => SeasonScreen.show(seat).await?,
        DAILY_TOP => DailyScreen.show(seat).await?,
        CLAN_TOP => ClanScreen.show(seat).await?,
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn top_button(seat: &Seat<'_>) -> Button {
    let looks = ("trophy", "tower_btn_leaderboard");
    Tower::button(seat, Style::Secondary, looks, TOP, &[])
}

pub fn clan_button(seat: &Seat<'_>, style: Style) -> Button {
    let looks = ("trophy", "tower_btn_clan_top");
    Tower::button(seat, style, looks, CLAN_TOP, &[])
}

fn alone(seat: &Seat<'_>, lines: &[String]) -> View {
    let mut sheet = Sheet::new(colors::COMBAT);
    sheet.lines(lines);
    sheet.into_view(vec![Tower::home_row(seat)])
}

/// What an empty ranking says instead.
fn or_empty(seat: &Seat<'_>, ranked: Vec<String>, empty: &str) -> Vec<String> {
    if ranked.is_empty() {
        vec![format!("*{}*", seat.said(empty))]
    } else {
        ranked
    }
}

fn climber_line(seat: &Seat<'_>, place: usize, user_id: &str, floors: i32) -> String {
    let floors = seat.told("tower_top_floors", &[("floors", &floors)]);
    format!("{} <@{user_id}> — {floors}", seat.place(place))
}

fn with_rooms(seat: &Seat<'_>, line: &str, rooms: i32) -> String {
    let rooms = seat.told("tower_top_rooms", &[("rooms", &rooms)]);
    format!("{line} · {rooms}")
}

struct SeasonScreen;

impl Screen for SeasonScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let (db, data_id) = (seat.db(), seat.data_id());
        let (tower, best, climber) = tokio::try_join!(
            PlayedTower::of_server(db, seat.guild_id()),
            ranking(db, data_id),
            seat.climber(),
        )?;
        let ranked = (1..).zip(&best);
        let ranked = ranked.map(|(place, (user_id, floors, rooms, ..))| {
            let line = climber_line(seat, place, user_id, *floors);
            // The oldest records don't tell how many rooms they had.
            if *rooms > 0 {
                with_rooms(seat, &line, *rooms)
            } else {
                line
            }
        });
        let ranked = or_empty(seat, ranked.collect(), "tower_top_empty");
        let title = seat.said("tower_top_title");
        let mut lines = vec![seat.header(&tower.rules(), &title)];
        let opened = tower.season_started_at().and_utc().timestamp();
        if opened > 0 {
            let when = format!("<t:{opened}:D>");
            let told = seat.told("tower_top_season", &[("when", &when)]);
            lines.push(format!("-# {told}"));
        }
        lines.push(String::new());
        lines.extend(ranked);
        lines.push(String::new());
        lines.push(seat.told("tower_top_you", &[("floors", &climber.best_floor)]));
        Ok(alone(seat, &lines))
    }
}

struct DailyScreen;

impl Screen for DailyScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let (db, guild_id) = (seat.db(), seat.guild_id());
        let (tower, climber, day) = tokio::try_join!(
            PlayedTower::of_server(db, guild_id),
            seat.climber(),
            day_of(db, guild_id),
        )?;
        let best = daily_ranking(db, seat.data_id(), &day.to_string()).await?;
        let ranked = (1..).zip(&best);
        let ranked = ranked.map(|(place, (user_id, floors, rooms, ..))| {
            let line = climber_line(seat, place, user_id, *floors);
            with_rooms(seat, &line, *rooms)
        });
        let ranked = or_empty(seat, ranked.collect(), "tower_daily_empty");
        let title = seat.said("tower_daily_title");
        let mut lines = vec![seat.header(&tower.rules(), &title)];
        lines.extend(daily::lines(seat, &climber, day));
        lines.push(format!("-# {}", seat.said("tower_daily_rules")));
        let [first, second, third] = PODIUM;
        let podium = seat.told(
            "tower_daily_podium",
            &[
                ("first", &first),
                ("second", &second),
                ("third", &third),
                ("shard", &seat.icon("rpgShard")),
            ],
        );
        lines.push(format!("-# {} {podium}", seat.icon("trophy")));
        lines.push(String::new());
        lines.extend(ranked);
        Ok(alone(seat, &lines))
    }
}

struct ClanScreen;

impl Screen for ClanScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let db = seat.db();
        let (tower, week) = tokio::try_join!(
            PlayedTower::of_clans(db, seat.guild_id()),
            ClanWeek::of(seat),
        )?;
        let rules = tower.rules();
        let Some(week) = week else {
            let told = seat.said("tower_refused_clan_closed");
            return Ok(alone(seat, &[seat.header(&rules, ""), told]));
        };
        let (standings, clans) = tokio::try_join!(
            standings(db, &week.event.id),
            clans::of_server(db, seat.data_id()),
        )?;
        // A clan taken away keeps its place, and isn't shown.
        let named = (1..).zip(&standings).filter_map(|(place, standing)| {
            let clan = clans.iter().find(|clan| clan.id == standing.clan_id)?;
            Some((place, clan, standing))
        });
        let ranked = named.take(CLANS_SHOWN).map(|(place, clan, standing)| {
            let (place, name) = (seat.place(place), without_format(&clan.name));
            let floors = seat.told("tower_top_floors", &[("floors", &standing.floors)]);
            let best = standing.climbers.first();
            let best = best.map(|(user_id, _)| format!(" · <@{user_id}>"));
            let best = best.unwrap_or_default();
            format!("{place} **{name}** — {floors}{best}")
        });
        let ranked = or_empty(seat, ranked.collect(), "tower_clan_top_empty");

        let end = on_their_clock(week.event.ends_at);
        let told = seat.told("tower_clan_top_rules", &[("end", &end)]);
        let title = seat.said("tower_clan_top_title");
        let mut lines = vec![
            seat.header(&rules, &title),
            format!("-# {told}"),
            String::new(),
        ];
        lines.extend(ranked);
        if let Some(clan) = &week.clan {
            let own = standings.iter().find(|one| one.clan_id == clan.key);
            let floors = own.map_or(0, |own| own.floors);
            lines.push(String::new());
            lines.push(seat.told(
                "tower_clan_top_you",
                &[("clan", &without_format(&clan.name)), ("floors", &floors)],
            ));
            lines.push(format!("-# {}", clan_milestones(seat, &week)));
        }
        Ok(alone(seat, &lines))
    }
}
