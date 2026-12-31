//! What a fight shows: the two gauges, the last blows and the buttons, then how it ended.
use base_discord::requests::messages::{
    Embed,
    components::{Button, Component, Style},
};
use discord_game_screens::{GameIcons, Panel, Rpg, Seat};
use guild_adventures::fights::{kinds::LedFight, outcome::Battle, turn_by_turn::Event};

use super::super::FightTexts;

const COLOR: u32 = 0x5865f2;
const SHOWN_LINES: usize = 5;

pub(super) trait Drawn {
    /// The gauge of the player.
    fn own_gauge(&self, seat: &Seat<'_>) -> String;
    fn foe_gauge(&self, seat: &Seat<'_>) -> String;

    fn picture(&self, seat: &Seat<'_>, log: &[String]) -> Embed;

    /// What the player may do, all of it closed once the fight `is_over`.
    fn buttons(&self, seat: &Seat<'_>, potions: i32, is_over: bool) -> Vec<Component>;

    /// What happened, in one line.
    fn told(&self, seat: &Seat<'_>, event: &Event) -> String;
}

impl Drawn for LedFight {
    fn own_gauge(&self, seat: &Seat<'_>) -> String {
        let (health, most) = (self.bout.health, self.bout.most_health());
        seat.emojis.health_in_fight(health as i64, most as i64)
    }

    fn foe_gauge(&self, seat: &Seat<'_>) -> String {
        let (health, most) = (self.bout.foe_health, self.bout.most_foe_health());
        seat.emojis.health_in_fight(health as i64, most as i64)
    }

    fn picture(&self, seat: &Seat<'_>, log: &[String]) -> Embed {
        let foe = self.creature();
        let level = foe.level.to_string();
        let names = [
            ("emoji", foe.emoji.as_str()),
            ("name", foe.name.as_str()),
            ("level", level.as_str()),
        ];
        let log = if log.is_empty() {
            seat.said("rpg_fight_combat_start_log")
        } else {
            log[log.len().saturating_sub(SHOWN_LINES)..].join("\n")
        };
        Embed {
            title: seat.said_with("rpg_fight_title", &names),
            description: Some(format!(
                "{}\n\n{}\n{}\n\n{}\n{}\n\n{}\n{log}",
                foe.description,
                seat.said("rpg_fight_you_label_block"),
                self.own_gauge(seat),
                seat.said_with("rpg_fight_enemy_label_block", &names),
                self.foe_gauge(seat),
                seat.said("rpg_fight_combat_log_label"),
            )),
            color: COLOR,
            ..Embed::default()
        }
    }

    fn buttons(&self, seat: &Seat<'_>, potions: i32, is_over: bool) -> Vec<Component> {
        let action = |style, looks: (&str, &str), action: &str| {
            Rpg::button(seat, style, looks, action, &[]).disabled(is_over)
        };
        let count = potions.to_string();
        let drink = Button::new(
            Style::Success,
            Rpg::id(seat, "combat_potion", &[]),
            seat.said_with("rpg_fight_btn_potion", &[("count", &count)]),
        );
        let drink = drink.with_emoji(&seat.emojis.icon("rpgPotion"));
        let attack = ("rpgAtk", "rpg_fight_btn_attack");
        let defend = ("rpgDef", "rpg_fight_btn_defend");
        let flee = ("rpgSpd", "rpg_fight_btn_flee");
        let mut rows = vec![Component::buttons(vec![
            action(Style::Primary, attack, "combat_attack"),
            action(Style::Secondary, defend, "combat_defend"),
            drink.disabled(is_over || potions == 0),
            action(Style::Danger, flee, "combat_flee"),
        ])];
        // One that rests stays there with the turns left: the player plans instead of
        // guessing.
        let skills = self.bout.skills().map(|(skill, wait)| {
            let label = if wait > 0 {
                format!("{} ({wait})", skill.name)
            } else {
                skill.name.to_string()
            };
            let id = Rpg::id(seat, &format!("combat_skill_{}", skill.id), &[]);
            let button = Button::new(Style::Success, id, label).with_emoji(skill.emoji);
            button.disabled(is_over || wait > 0)
        });
        let skills: Vec<Button> = skills.collect();
        if !skills.is_empty() {
            rows.push(Component::buttons(skills));
        }
        rows
    }

    fn told(&self, seat: &Seat<'_>, event: &Event) -> String {
        let foe = self.creature();
        let (emoji, name) = (foe.emoji.as_str(), foe.name.as_str());
        match event {
            Event::Struck {
                skill,
                damage,
                is_critical,
            } => {
                let (damage, critical) = (damage.to_string(), seat.critical(*is_critical));
                let mut values = vec![
                    ("dmg", damage.as_str()),
                    ("crit", critical.as_str()),
                    ("name", name),
                ];
                let Some(skill) = skill else {
                    return seat.said_with("rpg_fight_action_attack", &values);
                };
                values.extend([("emoji", skill.emoji), ("skill", skill.name)]);
                seat.said_with("rpg_fight_action_skill", &values)
            }
            Event::Helped(skill) => {
                let values = [("emoji", skill.emoji), ("skill", skill.name)];
                seat.said_with("rpg_fight_action_skill_support", &values)
            }
            Event::Guarded => seat.said("rpg_fight_action_defend"),
            Event::Drank { potion, health } => {
                let health = health.to_string();
                let values = [("item", potion.as_str()), ("hp", health.as_str())];
                seat.said_with("rpg_fight_action_potion", &values)
            }
            Event::NoPotion => seat.said("rpg_fight_no_potions"),
            Event::Evaded => {
                let values = [("emoji", emoji), ("name", name)];
                seat.said_with("rpg_fight_monster_evaded", &values)
            }
            Event::StruckBack {
                damage,
                is_critical,
            } => {
                let (damage, critical) = (damage.to_string(), seat.critical(*is_critical));
                let values = [
                    ("emoji", emoji),
                    ("name", name),
                    ("dmg", damage.as_str()),
                    ("crit", critical.as_str()),
                ];
                seat.said_with("rpg_fight_monster_turn_log", &values)
            }
            Event::Thorns { damage } => {
                let damage = damage.to_string();
                let values = [("dmg", damage.as_str()), ("emoji", emoji), ("name", name)];
                seat.said_with("rpg_fight_thorns_log", &values)
            }
        }
    }
}
