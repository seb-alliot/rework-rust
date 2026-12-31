//! A screen of the climb while it is drawn: who climbs, where, and the buttons that act on
//! it. They carry the version of the climb, so that an old message plays nothing twice.
use discord_game_screens::{GameIcons, Panel, Seat, Tower};
use guild_economy::tower::{climbs::UnderWay, settings::TowerRules};
use guild_rpg::tower::engine::{climb_stats_of, level_of, state::ClimbState};

use crate::home::look::TowerLook;
use base_discord::requests::messages::components::{Button, Component, Style};

/// The action of a button, before its code.
pub(super) const ACT: &str = "a";
pub(super) const ASK_TO_LEAVE: &str = "quitask";

pub struct Page<'a> {
    pub seat: &'a Seat<'a>,
    pub climb: &'a ClimbState,
    pub under_way: &'a UnderWay,
    pub rules: TowerRules<'a>,
    /// What the prices follow.
    pub level: i32,
    version: String,
}

impl<'a> Page<'a> {
    pub fn of(seat: &'a Seat<'a>, under_way: &'a UnderWay) -> Self {
        let climb = &under_way.climb;
        Self {
            seat,
            climb,
            under_way,
            rules: under_way.tower.rules(),
            level: level_of(climb, under_way.run.floor),
            version: under_way.run.version.to_string(),
        }
    }

    pub fn full_health(&self) -> f64 {
        climb_stats_of(self.climb).core.max_health
    }

    /// A button that plays `code`, with an icon of the bot and a text of its own.
    pub fn act(&self, code: &str, style: Style, icon: &str, label: &str) -> Button {
        self.act_with(code, style, &self.seat.emojis.icon(icon), label)
    }

    /// The same with the emoji of what it is about.
    pub fn act_with(&self, code: &str, style: Style, emoji: &str, label: &str) -> Button {
        self.seat
            .labelled(style, (emoji, label), ACT, &[&self.version, code])
    }

    /// Leaves whoever is met in the room.
    pub fn go_away(&self) -> Button {
        let label = self.seat.said("tower_btn_leave_shop");
        self.act("ml", Style::Secondary, "rpgDoor", &label)
    }

    pub fn potion(&self) -> Button {
        let count = self.climb.potions;
        let label = self.seat.told("rpg_fight_btn_potion", &[("count", &count)]);
        let is_useless = count == 0 || self.climb.hp >= self.full_health();
        self.act("pot", Style::Success, "rpgPotion", &label)
            .disabled(is_useless)
    }

    /// Drinking and leaving, under every screen without a fight.
    pub fn controls(&self) -> Component {
        let looks = ("rpgLeave", "tower_btn_leave");
        let leave = Tower::button(
            self.seat,
            Style::Danger,
            looks,
            ASK_TO_LEAVE,
            &[&self.version],
        );
        Component::buttons(vec![self.potion(), leave])
    }
}
