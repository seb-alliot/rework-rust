//! The room of the bosses: each with what stands between it and the player, and the wait
//! they share above. The dates of Discord count down by themselves.
use runique::prelude::*;

use super::CountedDown;
use crate::bag_screens::pages::Paged;
use base_database::db::now;
use base_discord::requests::messages::components::{Accessory, Button, Component, Style, Text};
use discord_game_screens::{GameIcons, GameText, Panel, Rpg, Screen, Seat, View, icons::colors};
use discord_shared::screens::embeds;
use entities_games::rpg_monster::Model as Monster;
use guild_adventures::fights::{
    creatures::{Prey, Wilds},
    tolls::Toll,
};
use guild_progression::{players::Playing, refusals::Stopped};

/// What `rpg:nav:` calls the room.
pub const BOSSES: &str = "boss";
const BOSSES_PER_PAGE: usize = 6;
const LONGEST_LINE: usize = 450;

pub struct BossRoom {
    /// From zero; brought back within the pages there are.
    pub page: i32,
}

/// Those a player may fight come first, then those that rest, the soonest back before.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Readiness {
    Ready,
    Resting(NaiveDateTime),
    Locked,
}

struct Row {
    boss: Monster,
    readiness: Readiness,
    kills: i64,
}

impl Screen for BossRoom {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let is_open = seat.settings().rpg_enabled;
        let bosses = if is_open {
            seat.creatures(true).await?
        } else {
            Vec::new()
        };
        if bosses.is_empty() {
            let why = if is_open {
                ("rpg_boss_not_found_title", "rpg_hub_boss_none")
            } else {
                ("rpg_travel_disabled_title", "rpg_boss_disabled_desc")
            };
            return Ok(Self::nothing(seat, why).await);
        }
        let player = seat.player().await?;
        let ids = bosses.iter().map(|boss| boss.id.as_str()).collect();
        let beaten = seat.victories_over(ids).await?;
        let mut rows: Vec<Row> = bosses
            .into_iter()
            .map(|boss| {
                let beaten = beaten.get(&boss.id);
                let back = beaten.and_then(|beaten| boss.rests_until(beaten.last));
                let readiness = if player.level < boss.level {
                    Readiness::Locked
                } else {
                    back.map_or(Readiness::Ready, Readiness::Resting)
                };
                Row {
                    readiness,
                    kills: beaten.map_or(0, |beaten| beaten.count),
                    boss,
                }
            })
            .collect();
        rows.sort_by_key(|row| (row.readiness, row.boss.level));

        let toll = Toll::of_boss(seat.settings());
        let pause = toll.left_for(&player).map(|left| now() + left);
        let pause_line = match pause {
            Some(until) => {
                let until = until.counted_down();
                let until = seat.said_with("rpg_boss_pause_until", &[("when", &until)]);
                format!("{} {until}", seat.emojis.icon("rpgRest"))
            }
            None => {
                let none = seat.said("rpg_boss_pause_none");
                format!("{} {none}", seat.emojis.icon("success"))
            }
        };
        let (energy, cost) = (player.energy.to_string(), toll.energy.to_string());
        let energy = [("energy", energy.as_str()), ("cost", cost.as_str())];
        let mut parts = vec![
            Component::text(format!(
                "## {} {}\n{pause_line}\n{} {}",
                seat.emojis.icon("rpgBoss"),
                seat.said("rpg_hub_boss_select_title"),
                seat.emojis.icon("rpgEnergy"),
                seat.said_with("rpg_boss_energy_line", &energy),
            )),
            Component::separator(true),
        ];
        let page = rows.page(self.page, BOSSES_PER_PAGE);
        parts.extend(page.shown.iter().map(|row| {
            // Want of energy or health closes nothing: the click then offers the potions.
            let is_closed = row.readiness != Readiness::Ready || pause.is_some();
            let id = Rpg::id(seat, "bossfight", &[&row.boss.id]);
            let button = Button::new(Style::Danger, id, seat.said("rpg_boss_fight_btn"));
            let line = Text::new(row.told(seat).shortened(LONGEST_LINE));
            Component::section(vec![line], Accessory::Button(button.disabled(is_closed)))
        }));
        let turning = Self::turning_row(seat, page.number, page.count);
        Ok(View::of_parts(colors::COMBAT, parts).with_rows([turning]))
    }
}

impl Row {
    fn told(&self, seat: &Seat<'_>) -> String {
        let boss = &self.boss;
        let icon = |name: &str| seat.emojis.icon(name);
        let status = match self.readiness {
            Readiness::Ready => {
                format!("{} {}", icon("success"), seat.said("rpg_boss_status_ready"))
            }
            Readiness::Resting(until) => {
                let until = until.counted_down();
                let resting = seat.said_with("rpg_boss_status_resting", &[("when", &until)]);
                format!("{} {resting}", icon("rpgRest"))
            }
            Readiness::Locked => {
                let level = boss.level.to_string();
                let locked = seat.said_with("rpg_boss_status_locked", &[("level", &level)]);
                format!("{} {locked}", icon("lock"))
            }
        };
        let sheet = format!(
            "{} {} · {} {} · {} {} · {} {}",
            icon("star"),
            boss.level,
            icon("rpgHp"),
            boss.health,
            icon("rpgAtk"),
            boss.attack,
            icon("rpgDef"),
            boss.defense,
        );
        let mut gains = format!(
            "{} {} XP · {} {}",
            icon("rpgXp"),
            boss.xp_reward,
            boss.coin_reward,
            seat.settings().currency_emoji,
        );
        if let Some(hours) = boss.boss_respawn_hours.filter(|hours| *hours != 0) {
            let hours = hours.to_string();
            let rest = seat.said_with("rpg_boss_respawn_every", &[("hours", &hours)]);
            gains.push_str(&format!(" · {rest}"));
        }
        if self.kills > 0 {
            let count = self.kills.to_string();
            let kills = seat.said_with("rpg_boss_kills", &[("count", &count)]);
            gains.push_str(&format!(" · {kills}"));
        }
        format!(
            "{} **{}**\n{status}\n{sheet}\n-# {gains}",
            boss.emoji, boss.name
        )
    }
}

/// A list of sections turned page by page, that can be read again.
pub(crate) trait Room {
    /// What `rpg:nav:` calls it.
    const NAME: &'static str;

    /// Why there is nothing to list, and the way back.
    fn nothing(seat: &Seat<'_>, (title, text): (&str, &str)) -> impl Future<Output = View> + Send {
        async move {
            let why = embeds::failure(seat.call.lang, &seat.said(title), seat.said(text)).await;
            View::of_embeds(vec![why]).with_rows([Rpg::home_row(seat)])
        }
    }

    /// The pages when there are several, a refresh, then the way back.
    fn turning_row(seat: &Seat<'_>, page: i32, page_count: i32) -> Component {
        let id_of = |page: i32| Rpg::id(seat, "nav", &[Self::NAME, &page.to_string()]);
        let plain = |id: String, label: String| Button::new(Style::Secondary, id, label);
        let mut buttons = Vec::with_capacity(5);
        if page_count > 1 {
            let place = format!("{} / {page_count}", page + 1);
            let before = plain(id_of(page - 1), seat.said("rpg_shop_prev"));
            let here = plain(Rpg::id(seat, "noop", &[]), place);
            let after = plain(id_of(page + 1), seat.said("rpg_shop_next"));
            buttons.push(before.disabled(page <= 0));
            buttons.push(here.disabled(true));
            buttons.push(after.disabled(page + 1 >= page_count));
        }
        let refresh = plain(id_of(page), seat.said("rpg_boss_refresh_btn"));
        buttons.push(refresh.with_emoji(&seat.emojis.icon("rpgRefresh")));
        buttons.push(Rpg::home_button(seat));
        Component::buttons(buttons)
    }
}

impl Room for BossRoom {
    const NAME: &'static str = BOSSES;
}
