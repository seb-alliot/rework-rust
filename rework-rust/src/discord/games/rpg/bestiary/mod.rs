//! The bestiary: every creature of the server, and how the player fared against each
//! (`buildBestiaryView` and what follows of `rpgPanelService.ts`).
mod sheet;
mod tracking;

use runique::prelude::*;

use self::{sheet::CreatureSheet, tracking::Tracks};
use crate::bag_screens::pages::Paged;
use base_discord::requests::messages::{
    components::{Accessory, Button, Component, Style, Text},
    menus::{Asked, Choice, Menu},
};
use discord_game_screens::{
    GameIcons, GameText, Panel, Route, Rpg, Screen, Seat, View, icons::colors,
};
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use entities_games::rpg_monster::Model as Monster;
use guild_adventures::{
    bestiary::{Entry, HuntBook},
    fights::creatures::Prey,
};
use guild_progression::{players::Playing, refusals::Stopped};

/// What `rpg:nav:` calls the screen.
pub const BESTIARY: &str = "bestiary";
const OPEN: &str = "bestopen";
const FILTER: &str = "bestfilter";
const PER_PAGE: usize = 6;
const LONGEST_LINE: usize = 600;
const LONGEST_CHOICE: usize = 100;

/// `false` for a button or a menu that isn't about the bestiary.
pub async fn pressed(
    seat: &Seat<'_>,
    pressed: &ComponentCall,
    route: &Route<'_>,
) -> Result<bool, Failed> {
    let at = |first: usize| BestiaryScreen::at(route.part(first), route.number(first + 1));
    let creature_id = route.part(0).unwrap_or_default();
    match (route.action, route.part(0)) {
        ("nav", Some(BESTIARY)) => at(1).show(seat).await?,
        // Another filter starts again at its first page.
        (FILTER, _) => {
            let chosen = pressed.values.first().map(String::as_str);
            BestiaryScreen::at(chosen, 0).show(seat).await?;
        }
        (OPEN, _) => at(1).sheet_of(creature_id).show(seat).await?,
        (action @ (tracking::START | tracking::STOP), _) => {
            let creature = (action == tracking::START).then_some(creature_id);
            let done = seat.follow(creature).await;
            let list = at(2);
            if route.part(1) == Some(tracking::FROM_SHEET) {
                let sheet = list.sheet_of(creature_id);
                sheet.show_done(seat, done).await?;
            } else {
                list.show_done(seat, done).await?;
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Filter {
    #[default]
    All,
    Discovered,
    Unknown,
    Bosses,
}

impl Filter {
    const EACH: [Self; 4] = [Self::All, Self::Discovered, Self::Unknown, Self::Bosses];

    const fn written(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Discovered => "discovered",
            Self::Unknown => "unknown",
            Self::Bosses => "boss",
        }
    }

    const fn keeps(self, entry: &Entry) -> bool {
        match self {
            Self::All => true,
            Self::Discovered => entry.record.is_discovered(),
            Self::Unknown => !entry.record.is_discovered(),
            Self::Bosses => entry.creature.is_boss,
        }
    }

    fn label(self, seat: &Seat<'_>) -> String {
        seat.said(match self {
            Self::All => "rpg_bestiary_filter_all",
            Self::Discovered => "rpg_bestiary_filter_discovered",
            Self::Unknown => "rpg_bestiary_filter_unknown",
            Self::Bosses => "rpg_bestiary_filter_boss",
        })
    }
}

/// The list: every creature on its first page, unless told otherwise.
#[derive(Clone, Copy, Debug, Default)]
pub struct BestiaryScreen {
    filter: Filter,
    /// From zero; brought back within the pages there are.
    page: i32,
}

impl BestiaryScreen {
    fn at(filter: Option<&str>, page: i32) -> Self {
        let mut filters = Filter::EACH.into_iter();
        let filter = filters.find(|known| Some(known.written()) == filter);
        Self {
            filter: filter.unwrap_or_default(),
            page: Ord::max(0, page),
        }
    }

    /// The sheet of a creature, which leads back here.
    const fn sheet_of(self, creature_id: &str) -> CreatureSheet<'_> {
        CreatureSheet {
            creature_id,
            back: self,
        }
    }

    /// The name of the button that opens the list on `page`.
    fn id(self, seat: &Seat<'_>, page: i32) -> String {
        let page = page.to_string();
        Rpg::id(seat, "nav", &[BESTIARY, self.filter.written(), &page])
    }

    fn filters(self, seat: &Seat<'_>) -> Component {
        let choices = Filter::EACH.map(|filter| Choice {
            label: filter.label(seat).shortened(LONGEST_CHOICE),
            value: filter.written().to_string(),
            is_chosen: filter == self.filter,
            ..Choice::default()
        });
        let asked = Asked::one(
            Rpg::id(seat, FILTER, &[]),
            seat.said("rpg_bestiary_filter_placeholder"),
        );
        Component::menu(Menu::of_choices(asked, choices.into()))
    }
}

impl Screen for BestiaryScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let (book, hunter) = tokio::try_join!(HuntBook::read(seat), seat.player())?;
        let tally = book.tally();
        let user = &seat.call.user;
        let name = user.global_name.as_ref().unwrap_or(&user.name);
        let (known, total) = (tally.discovered.to_string(), book.entries.len().to_string());
        let heading = format!(
            "## {} {}\n{}",
            seat.emojis.icon("rpgBestiary"),
            seat.said_with("rpg_bestiary_title", &[("name", name)]),
            seat.said_with(
                "rpg_bestiary_progress",
                &[("discovered", &known), ("total", &total)],
            ),
        );
        let fights = seat.said_with(
            "rpg_bestiary_tracker",
            &[
                ("kills", &tally.kills.to_string()),
                ("defeats", &tally.defeats.to_string()),
                ("rate", &tally.win_percent().to_string()),
                ("bosses", &tally.bosses.to_string()),
            ],
        );

        let kept = book.entries.iter().filter(|entry| self.filter.keeps(entry));
        let kept: Vec<&Entry> = kept.collect();
        let page = kept.page(self.page, PER_PAGE);
        let here = Self {
            page: page.number,
            ..*self
        };
        let mut parts = vec![
            Component::text(heading),
            Component::text(fights),
            Component::separator(true),
            Component::text(format!("### {} ({})", self.filter.label(seat), kept.len())),
        ];
        if kept.is_empty() {
            let none = seat.said("rpg_bestiary_empty_desc");
            parts.push(Component::text(format!("*{none}*")));
        }
        parts.extend(page.shown.iter().map(|entry| {
            let creature = &entry.creature;
            let line = told(seat, entry).shortened(LONGEST_LINE);
            let button = if entry.record.is_discovered() {
                let page = here.page.to_string();
                let state = [creature.id.as_str(), self.filter.written(), &page];
                let label = seat.said("rpg_bestiary_open_btn");
                Button::new(Style::Primary, Rpg::id(seat, OPEN, &state), label)
            } else if creature.may_be_tracked_at(hunter.level) {
                // Nothing to open yet, but it can be looked for.
                let is_tracked = hunter.tracked_monster_id.as_ref() == Some(&creature.id);
                seat.track_button(&creature.id, is_tracked, tracking::FROM_LIST, here)
            } else {
                return Component::text(line);
            };
            Component::section(vec![Text::new(line)], Accessory::Button(button))
        }));
        let turning = Rpg::pages_row(seat, page.number, page.count, |page| self.id(seat, page));
        Ok(View::of_parts(colors::WILD, parts).with_rows([self.filters(seat), turning]))
    }
}

/// A creature in the list; one never fought only tells its level.
fn told(seat: &Seat<'_>, entry: &Entry) -> String {
    let (creature, record) = (&entry.creature, &entry.record);
    let icon = |name: &str| seat.emojis.icon(name);
    let level = creature.level;
    if !record.is_discovered() {
        let mark = if creature.is_boss {
            icon("rpgBoss")
        } else {
            "❔".to_string()
        };
        let name = seat.said("rpg_bestiary_unknown_name");
        let level = level.to_string();
        let hint = seat.said_with("rpg_bestiary_unknown_hint", &[("level", &level)]);
        return format!("{mark} **{name}**\n-# {hint}");
    }
    let (kills, defeats) = (record.kills.to_string(), record.defeats.to_string());
    let tally = [("kills", kills.as_str()), ("defeats", defeats.as_str())];
    let tally = seat.said_with("rpg_bestiary_tally", &tally);
    format!(
        "{} **{}**{}\n{} {level} · {} {} · {} {} · {} {} · {} {}\n-# {tally}",
        creature.emoji,
        creature.name,
        seat.boss_tag(creature),
        icon("star"),
        icon("rpgHp"),
        creature.health,
        icon("rpgAtk"),
        creature.attack,
        icon("rpgDef"),
        creature.defense,
        icon("rpgSpd"),
        creature.speed,
    )
}

trait BestiaryTexts {
    /// After the name of a boss, nothing for the others.
    fn boss_tag(&self, creature: &Monster) -> String;
}

impl BestiaryTexts for Seat<'_> {
    fn boss_tag(&self, creature: &Monster) -> String {
        if creature.is_boss {
            format!(" {}", self.said("rpg_bestiary_boss_tag"))
        } else {
            String::new()
        }
    }
}
