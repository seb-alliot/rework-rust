//! The sheet of a character. Each number has its own button, only while there are points to
//! spend.
use super::{CHARACTER, SKILL_TREE, SPEND_POINT, class_menu};
use crate::bag_screens::{item_texts::ItemTexts, title_menu::TitleMenu};
use base_discord::requests::messages::components::{Accessory, Button, Component, Style, Text};
use discord_game_screens::{GameIcons, GameText, Panel, Rpg, Screen, Seat, View, icons::colors};
use entities_games::rpg_profile::Model as Player;
use guild_adventures::character::points::{Number, spend};
use guild_progression::{
    players::{Playing, titles::Titles},
    refusals::Stopped,
    worth::Belongings,
};
use guild_rpg::{
    characters::statistics::Statistics,
    fighters::classes::{Class, Skill, class},
};

const LONGEST_SKILLS: usize = 2_000;

pub struct CharacterScreen;

impl Screen for CharacterScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let db = seat.db();
        let player = seat.player().await?;
        let settings = seat.settings();
        let belongings = Belongings::of(db, settings, std::slice::from_ref(&player)).await?;
        let fighter = belongings.fighter_of(&player);
        let titles = player.owned_titles(db).await?;
        let title_id = player.active_title_id.as_deref();
        let opens_at = seat.rule("classUnlockLevel");
        let class = class(player.class_name.as_deref());

        let described = class.map_or_else(
            || seat.said_number("rpg_character_no_class_desc", "level", opens_at),
            |class| {
                format!(
                    "{} **{}** — *{}*",
                    class.emoji, class.name, class.description
                )
            },
        );
        let icon = seat.emojis.icon("rpgCharacter");
        let head = seat.said("rpg_character_title");
        let has_points = player.stat_points > 0;
        let points = if has_points {
            seat.said_number("rpg_character_points_value", "points", player.stat_points)
        } else {
            format!("*{}*", seat.said("rpg_character_no_points"))
        };
        let numbers = seat.said("rpg_character_field_base_stats");
        let mut parts = vec![
            Component::text(format!("## {icon} {head}\n{described}")),
            Component::separator(true),
            Component::text(format!("### {numbers}\n{points}")),
        ];
        for number in Number::EACH {
            let line = number_line(seat, number, &player, &fighter.statistics);
            parts.push(if has_points {
                let id = Rpg::id(seat, SPEND_POINT, &[number.key()]);
                let label = seat.said("rpg_character_allocate_btn");
                let raise = Button::new(Style::Success, id, label);
                Component::section(vec![Text::new(line)], Accessory::Button(raise))
            } else {
                Component::text(line)
            });
        }
        if let Some(class) = class {
            parts.push(Component::separator(true));
            parts.push(Component::text(skills_text(seat, class, &fighter.skills)));
        }
        if !titles.is_empty() {
            let mut owned = titles.iter().map(|(title, _)| title);
            let worn = owned.find(|title| Some(title.id.as_str()) == title_id);
            let worn = worn.map_or_else(
                || format!("*{}*", seat.said("rpg_character_title_none")),
                |title| {
                    let name = [("title", title.name.as_str())];
                    let worn = seat.said_with("rpg_character_title_active", &name);
                    let bonuses = seat.bonuses_of(title);
                    format!("{worn}\n{bonuses}").trim_end().to_string()
                },
            );
            let count = titles.len().to_string();
            let field = seat.said_with("rpg_character_field_titles", &[("count", &count)]);
            parts.push(Component::separator(true));
            parts.push(Component::text(format!("### {field}\n{worn}")));
        }

        let mut rows = Vec::with_capacity(3);
        rows.extend(seat.titles_row(&titles, title_id, CHARACTER));
        if player.level >= opens_at {
            rows.push(class_menu::row(seat, &player));
        }
        let style = if player.skill_points > 0 {
            Style::Success
        } else {
            Style::Secondary
        };
        let looks = ("rpgEnchant", "rpg_hub_btn_skilltree");
        rows.push(Component::buttons(vec![
            Rpg::button(seat, style, looks, "nav", &[SKILL_TREE]),
            Rpg::home_button(seat),
        ]));
        Ok(View::of_parts(colors::HUB, parts).with_rows(rows))
    }
}

const fn label_of(number: Number) -> &'static str {
    match number {
        Number::Attack => "rpg_stat_attack",
        Number::Defense => "rpg_stat_defense",
        Number::Speed => "rpg_stat_speed",
        Number::MaxHealth => "rpg_stat_health",
    }
}

/// The number of the character, then what it is worth with their gear, their tree and their
/// village: what a point will really move.
fn number_line(
    seat: &Seat<'_>,
    number: Number,
    player: &Player,
    statistics: &Statistics,
) -> String {
    let (emoji, own, worth) = match number {
        Number::Attack => ("⚔️", player.attack, statistics.attack),
        Number::Defense => ("🛡️", player.defense, statistics.defense),
        Number::Speed => ("💨", player.speed, statistics.speed),
        Number::MaxHealth => ("❤️", player.max_health, statistics.max_health),
    };
    let label = seat.said(label_of(number));
    let line = format!("{emoji} **{label}** — `{own}`");
    // Both are whole.
    let more = worth as i64 - i64::from(own);
    if more == 0 {
        return line;
    }
    let values = [("total", worth.to_string()), ("bonus", format!("{more:+}"))];
    let values = values
        .each_ref()
        .map(|(name, value)| (*name, value.as_str()));
    let worth = seat.said_with("rpg_character_stat_effective", &values);
    format!("{line} {worth}")
}

/// The passive and the skills of the class, then those of the tree, apart: they are bought,
/// they don't come with the levels.
fn skills_text(seat: &Seat<'_>, class: &Class, known: &[Skill]) -> String {
    let described =
        |skill: &Skill| format!("{} **{}** — {}", skill.emoji, skill.name, skill.description);
    let mut lines: Vec<String> = class
        .skills
        .iter()
        .map(|skill| {
            let status = if known.iter().any(|known| known.id == skill.id) {
                let turns = skill.cooldown_turns;
                seat.said_number("rpg_character_skill_unlocked", "cooldown", turns)
            } else {
                let level = skill.level_required;
                seat.said_number("rpg_character_skill_locked", "level", level)
            };
            format!("{}\n-# {status}", described(skill))
        })
        .collect();
    let is_of_class = |skill: &&Skill| class.skills.iter().any(|own| own.id == skill.id);
    let bought: Vec<String> = known
        .iter()
        .filter(|skill| !is_of_class(skill))
        .map(described)
        .collect();
    if !bought.is_empty() {
        let field = seat.said("rpg_character_field_tree_skills");
        lines.push(format!("### {field}"));
        lines.extend(bought);
    }
    format!(
        "### {}\n**{}** — {}\n\n### {}\n{}",
        seat.said("rpg_character_field_passive"),
        class.passive_name,
        class.passive_description,
        seat.said("rpg_character_field_skills"),
        lines.join("\n\n").shortened(LONGEST_SKILLS),
    )
}

pub(super) async fn point_spent(seat: &Seat<'_>, number: Number) -> Result<String, Stopped> {
    let (gain, left) = spend(seat, number).await?;
    Ok(seat.said_with(
        "rpg_character_point_spent",
        &[
            ("stat", &seat.said(label_of(number))),
            ("gain", &gain.to_string()),
            ("remaining", &left.to_string()),
        ],
    ))
}
