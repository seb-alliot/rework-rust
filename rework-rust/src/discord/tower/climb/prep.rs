//! Before a climb: the skills are bought with shards for this climb alone, and curses are
//! chosen for more shards. The buttons keep both choices, one bit for each.
use runique::prelude::tokio;

use base_discord::requests::messages::components::{Button, Component, Style};
use discord_game_screens::{Panel, Screen, Seat, Tower, View, icons::colors};
use guild_economy::tower::climbs::{Climbing, PlayedTower};
use guild_progression::{players::Playing, refusals::Stopped};
use guild_rpg::{
    chance::js_numbers::rounded,
    tower::{choices::Heat, engine::HEAT_SHARDS},
};

use super::names::TowerNames;
use crate::home::{look::TowerLook, sheet::Sheet};

const SKILLS_SHOWN: usize = 10;
const IN_A_ROW: usize = 5;
pub(super) const PREPARE: &str = "prep";
pub(super) const GO: &str = "go";

#[derive(Clone, Copy, Debug, Default)]
pub struct PrepScreen {
    pub skills: i32,
    pub heats: i32,
}

const fn has(mask: i32, place: usize) -> bool {
    mask & (1 << place) != 0
}

/// The bits of a choice among `count`.
const fn all_of(count: usize) -> i32 {
    (1 << count) - 1
}

impl PrepScreen {
    /// The button that leads to these choices.
    fn button(self, seat: &Seat<'_>, (style, emoji, label): (Style, &str, &str)) -> Button {
        let (skills, heats) = (self.skills.to_string(), self.heats.to_string());
        seat.labelled(style, (emoji, label), PREPARE, &[&skills, &heats])
    }
}

impl Screen for PrepScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let tower = PlayedTower::of_server(seat.db(), seat.guild_id()).await?;
        let (climber, entry) = tokio::try_join!(seat.climber(), seat.entry(&tower, false))?;
        let rules = tower.rules();
        let known = entry.skills.iter().take(SKILLS_SHOWN);
        let known: Vec<_> = known.collect();
        let chosen = Self {
            skills: self.skills & all_of(known.len()),
            heats: self.heats & all_of(Heat::ALL.len()),
        };
        let shard = seat.shard(&rules);
        let mut sheet = Sheet::new(colors::COMBAT);
        let balance = seat.told(
            "tower_prep_balance",
            &[("shards", &climber.shards), ("emoji", &shard)],
        );
        sheet.lines(&[
            seat.header(&rules, &seat.said("tower_prep_title")),
            format!("-# {balance}"),
        ]);

        let mut cost = 0;
        if !known.is_empty() {
            let mut lines = vec![
                format!("### {}", seat.said("tower_prep_skills_title")),
                seat.said("tower_prep_desc"),
            ];
            for (at, skill) in known.iter().enumerate() {
                let price = skill.price(rules.skill_price);
                let mark = if has(chosen.skills, at) {
                    cost += price;
                    format!("{} ", seat.icon("success"))
                } else {
                    String::new()
                };
                let price = seat.told(
                    "tower_prep_skill_price",
                    &[
                        ("price", &price),
                        ("emoji", &shard),
                        ("tier", &skill.tier.unwrap_or(1)),
                    ],
                );
                let (emoji, name) = (&skill.emoji, &skill.name);
                let about = seat.skill_about(skill);
                lines.push(format!("{mark}{emoji} **{name}** · {price}\n-# {about}"));
            }
            sheet.lines(&lines);
        }
        sheet.lines(&chosen.heat_lines(seat));

        let skills: Vec<_> = known
            .iter()
            .enumerate()
            .map(|(at, skill)| {
                let style = if has(chosen.skills, at) {
                    Style::Success
                } else {
                    Style::Secondary
                };
                let next = Self {
                    skills: chosen.skills ^ (1 << at),
                    ..chosen
                };
                next.button(seat, (style, &skill.emoji, &skill.name))
            })
            .collect();
        let mut rows: Vec<Component> = skills
            .chunks(IN_A_ROW)
            .map(|row| Component::buttons(row.to_vec()))
            .collect();
        let warning = seat.icon("warning");
        let heats = Heat::ALL.into_iter().enumerate().map(|(at, heat)| {
            let style = if has(chosen.heats, at) {
                Style::Danger
            } else {
                Style::Secondary
            };
            let next = Self {
                heats: chosen.heats ^ (1 << at),
                ..chosen
            };
            next.button(seat, (style, &warning, &seat.heat(heat)))
        });
        rows.push(Component::buttons(heats.collect()));

        let label = if cost > 0 {
            let values: [(&str, &dyn std::fmt::Display); 2] =
                [("cost", &cost), ("currency", &rules.currency_name)];
            seat.told("tower_btn_enter_paid", &values)
        } else {
            seat.said("tower_btn_enter")
        };
        let masks = [chosen.skills.to_string(), chosen.heats.to_string()];
        let go = seat.labelled(
            Style::Primary,
            (&seat.icon("rpgDoor"), &label),
            GO,
            &[&masks[0], &masks[1]],
        );
        rows.push(Component::buttons(vec![
            go.disabled(cost > climber.shards),
            Tower::home_button(seat),
        ]));
        Ok(sheet.into_view(rows))
    }
}

impl PrepScreen {
    fn heat_lines(self, seat: &Seat<'_>) -> Vec<String> {
        let each = rounded(HEAT_SHARDS * 100.0);
        let mut lines = vec![
            format!("### {}", seat.said("tower_prep_heat_title")),
            seat.told("tower_prep_heat_desc", &[("percent", &each)]),
        ];
        lines.extend(Heat::ALL.into_iter().enumerate().map(|(at, heat)| {
            let mark = if has(self.heats, at) {
                format!("{} ", seat.icon("warning"))
            } else {
                String::new()
            };
            format!("{mark}**{}** — {}", seat.heat(heat), seat.heat_about(heat))
        }));
        let count = Heat::of_mask(self.heats).len();
        if count > 0 {
            let more = rounded(HEAT_SHARDS * count as f64 * 100.0);
            let told = seat.told("tower_prep_heat_bonus", &[("percent", &more)]);
            lines.push(format!("-# {told}"));
        }
        lines
    }
}
