//! The skill tree: its three branches side by side, what it gives, and the next ranks to
//! buy.
use super::{LEARN, RESPEC};
use crate::bag_screens::item_texts::ItemTexts;
use base_discord::requests::messages::{
    Embed,
    components::{Button, Component, Style},
    menus::{Asked, Choice, Menu},
};
use discord_game_screens::{GameIcons, GameText, Panel, Rpg, Screen, Seat, View, icons::colors};
use entities_games::rpg_profile::Model as Player;
use guild_adventures::character::{
    skill_tree::{Block, Learnt, learn, respec},
    tree_nodes::{BRANCHES, Branch, Node},
};
use guild_progression::{players::Playing, refusals::Stopped};
use guild_rpg::{characters::bonuses::Bonuses, fighters::classes::class};

const LONGEST_FIELD: usize = 1_024;
const LONGEST_LABEL: usize = 100;
const MOST_CHOICES: usize = 25;

pub struct SkillTreeScreen;

impl Screen for SkillTreeScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let home = Rpg::home_row(seat);
        let player = seat.player().await?;
        let opens_at = seat.rule("classUnlockLevel");
        let icon = seat.emojis.icon("rpgEnchant");
        let mut embed = Embed {
            title: format!("{icon} {}", seat.said("rpg_skilltree_title")),
            color: colors::HUB,
            ..Embed::default()
        };
        let class = class(player.class_name.as_deref());
        let Some(class) = class.filter(|_| player.level >= opens_at) else {
            let locked = seat.said_number("rpg_skilltree_locked_desc", "level", opens_at);
            embed.description = Some(locked);
            return Ok(View::of_embeds(vec![embed]).with_rows([home]));
        };

        let learnt = Learnt::by(seat.db(), &player).await?;
        let spent = learnt.spent();
        embed.description = Some(seat.said_with(
            "rpg_skilltree_desc",
            &[
                ("emoji", class.emoji),
                ("className", class.name),
                ("points", &player.skill_points.to_string()),
                ("spent", &spent.to_string()),
            ],
        ));
        let branches: Vec<&Branch> = BRANCHES
            .iter()
            .filter(|branch| branch.class_id == class.id)
            .collect();
        for branch in &branches {
            let nodes = branch.nodes.iter();
            let lines: Vec<String> = nodes
                .map(|node| node_line(seat, node, &learnt, &player))
                .collect();
            let name = seat.said_with("rpg_skilltree_branch", &[("name", branch.name)]);
            let value = lines.join("\n").shortened(LONGEST_FIELD);
            embed.fields.push((name, value, true));
        }
        let bonuses = bonuses_line(seat, &learnt.bonuses()).shortened(LONGEST_FIELD);
        let field = seat.said("rpg_skilltree_field_bonuses");
        embed.fields.push((field, bonuses, false));
        let skills = learnt.skills();
        let skills: Vec<String> = skills
            .map(|skill| format!("{} **{}** — {}", skill.emoji, skill.name, skill.description))
            .collect();
        if !skills.is_empty() {
            let field = seat.said("rpg_skilltree_field_skills");
            let skills = skills.join("\n").shortened(LONGEST_FIELD);
            embed.fields.push((field, skills, false));
        }

        let nodes = branches.iter().flat_map(|branch| branch.nodes);
        let open = nodes.filter(|node| learnt.block(node, &player).is_none());
        let choices: Vec<Choice> = open
            .take(MOST_CHOICES)
            .map(|node| choice(seat, node, learnt.rank_of(node.id)))
            .collect();
        let mut rows = Vec::with_capacity(3);
        if choices.is_empty() {
            embed.footer = Some(seat.said("rpg_skilltree_none_available"));
        } else {
            let asked = Asked::one(
                Rpg::id(seat, LEARN, &[]),
                seat.said("rpg_skilltree_select_placeholder"),
            );
            rows.push(Component::menu(Menu::of_choices(asked, choices)));
        }
        if spent > 0 {
            let price = seat.rule("respecCost");
            let label = format!("{} ({price})", seat.said("rpg_skilltree_respec_btn"));
            let empty = Button::new(Style::Danger, Rpg::id(seat, RESPEC, &[]), label)
                .with_emoji("♻️")
                .disabled(player.balance < price);
            rows.push(Component::buttons(vec![empty]));
        }
        rows.push(home);
        Ok(View::of_embeds(vec![embed]).with_rows(rows))
    }
}

/// A node: its rank, then its price or what keeps it closed.
fn node_line(seat: &Seat<'_>, node: &Node, learnt: &Learnt, player: &Player) -> String {
    let rank = seat.said_with(
        "rpg_skilltree_node_rank",
        &[
            ("rank", &learnt.rank_of(node.id).to_string()),
            ("max", &node.most_rank().to_string()),
        ],
    );
    let (mark, status) = match learnt.block(node, player) {
        Some(Block::Mastered) => ("✅", seat.said("rpg_skilltree_status_maxed")),
        Some(Block::Level) => {
            let level = node.level_required;
            let text = "rpg_skilltree_status_level";
            ("🔒", seat.said_number(text, "level", level))
        }
        Some(Block::After(name)) => {
            let text = "rpg_skilltree_status_requires";
            ("🔗", seat.said_with(text, &[("names", name)]))
        }
        Some(Block::Points) => {
            let text = "rpg_skilltree_status_points";
            ("⚪", seat.said_number(text, "cost", node.cost))
        }
        None => {
            let text = "rpg_skilltree_node_cost";
            ("🟢", seat.said_number(text, "cost", node.cost))
        }
    };
    let Node {
        emoji,
        name,
        description,
        ..
    } = node;
    format!("{emoji} **{name}** ({rank}) · {mark} {status}\n*{description}*")
}

fn choice(seat: &Seat<'_>, node: &Node, rank: i32) -> Choice {
    let label = format!("{} ({}/{})", node.name, rank + 1, node.most_rank());
    let price = seat.said_number("rpg_skilltree_node_cost", "cost", node.cost);
    Choice {
        label: label.shortened(LONGEST_LABEL),
        value: node.id.to_string(),
        description: price.as_description(),
        emoji: node.emoji.as_emoji(),
        is_chosen: false,
    }
}

/// All that the tree adds, on one line.
fn bonuses_line(seat: &Seat<'_>, bonuses: &Bonuses) -> String {
    let icon = |name: &str| seat.emojis.icon(name);
    let share = |share: f64| (share * 100.0).round();
    let lines = [
        (icon("rpgAtk"), "y2_rpg_bonus_atk_flat", bonuses.attack),
        (icon("rpgDef"), "y2_rpg_bonus_def_flat", bonuses.defense),
        (icon("rpgSpd"), "y2_rpg_bonus_spd_flat", bonuses.speed),
        (icon("rpgHp"), "y2_rpg_bonus_hp_flat", bonuses.max_health),
        (
            icon("rpgAtk"),
            "y2_rpg_bonus_atk_pct",
            share(bonuses.attack_share),
        ),
        (
            icon("rpgDef"),
            "y2_rpg_bonus_def_pct",
            share(bonuses.defense_share),
        ),
        (
            icon("rpgSpd"),
            "y2_rpg_bonus_spd_pct",
            share(bonuses.speed_share),
        ),
        (
            icon("rpgHp"),
            "y2_rpg_bonus_hp_pct",
            share(bonuses.max_health_share),
        ),
        (
            icon("rpgCrit"),
            "y2_rpg_bonus_crit",
            share(bonuses.critical_chance),
        ),
        (
            "🪓".to_string(),
            "y2_rpg_bonus_pierce",
            share(bonuses.armor_piercing),
        ),
        (
            "🛡️".to_string(),
            "y2_rpg_bonus_reduction",
            share(bonuses.damage_reduction),
        ),
        (
            "🩸".to_string(),
            "y2_rpg_bonus_lifesteal",
            share(bonuses.lifesteal),
        ),
        (
            "🌵".to_string(),
            "y2_rpg_bonus_thorns",
            share(bonuses.thorns),
        ),
    ];
    let given = lines.into_iter().filter(|(.., number)| *number > 0.0);
    let lines: Vec<String> = given
        .map(|(mark, text, number)| {
            let told = seat.said_with(text, &[("value", &number.to_string())]);
            format!("{mark} {told}")
        })
        .collect();
    if lines.is_empty() {
        seat.said("rpg_skilltree_no_bonus")
    } else {
        lines.join(" · ")
    }
}

pub(super) async fn learnt(seat: &Seat<'_>, node_id: &str) -> Result<String, Stopped> {
    let bought = learn(seat, node_id).await?;
    Ok(seat.said_with(
        "rpg_skilltree_unlocked",
        &[
            ("emoji", bought.node.emoji),
            ("name", bought.node.name),
            ("rank", &bought.rank.to_string()),
            ("points", &bought.points_left.to_string()),
        ],
    ))
}

pub(super) async fn emptied(seat: &Seat<'_>) -> Result<String, Stopped> {
    let (points, price) = respec(seat).await?;
    Ok(seat.said_with(
        "rpg_skilltree_respec_done",
        &[
            ("points", &points.to_string()),
            ("cost", &price.to_string()),
        ],
    ))
}
