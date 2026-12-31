//! The recipes, those the player can craft first, and where to find what they lack.
use runique::prelude::HashSet;

use super::CRAFT;
use base_discord::requests::messages::{
    Embed,
    components::Component,
    menus::{Asked, Choice, Menu},
};
use base_writing::sent_values::{cut_text, length};
use discord_game_screens::{GameIcons, GameText, Panel, Rpg, Screen, Seat, View, icons::colors};
use guild_adventures::workshop::crafting::{Craftable, Sources, craft, craftables, sources};
use guild_progression::{players::Playing, refusals::Stopped};

const MOST_SHOWN: usize = 10;
const MOST_CHOICES: usize = 25;
const LONGEST_FIELD: usize = 1_024;
const LONGEST_LABEL: usize = 100;
/// More creatures than that don't fit on a line.
const MOST_CREATURES: usize = 3;
const LONGEST_SOURCE: usize = 120;
/// What the lines that say where to find a material may take in all.
const MOST_SOURCES: usize = 2_500;
/// What a message may hold is 4000 characters, menus included: some is kept for the note a
/// craft adds.
const MOST_TEXT: usize = 3_600;

pub struct CraftScreen;

impl Screen for CraftScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let home = Rpg::home_row(seat);
        let player = seat.player().await?;
        let craftables = craftables(seat, &player).await?;
        let mut embed = Embed {
            title: seat.said("rpg_craft_title"),
            description: Some(seat.said("rpg_craft_desc")),
            color: colors::CRAFT,
            ..Embed::default()
        };
        if craftables.is_empty() {
            embed.description = Some(seat.said("rpg_craft_empty"));
            return Ok(View::of_embeds(vec![embed]).with_rows([home]));
        }

        let shown = &craftables[..Ord::min(MOST_SHOWN, craftables.len())];
        let materials = shown.iter().flat_map(|one| &one.materials);
        let missing = materials.filter(|material| material.is_missing());
        let missing: HashSet<&str> = missing.map(|material| material.name.as_str()).collect();
        let sources = sources(seat, &missing).await?;

        let choices = choices(seat, &craftables);
        // The sources only take the room that all the rest leaves.
        let bare = shown.iter().map(|one| {
            let (name, value) = field(seat, one, |_| None);
            length(&name) + length(&value)
        });
        let offered = choices.iter().map(|choice| {
            let description = choice.description.as_deref().unwrap_or_default();
            length(&choice.label) + length(description)
        });
        let written = bare.chain(offered).sum::<usize>()
            + length(&embed.title)
            + embed.description.as_deref().map_or(0, length);
        let mut room = Ord::min(MOST_SOURCES, MOST_TEXT.saturating_sub(written));
        for one in shown {
            let (name, value) = field(seat, one, |material| {
                let source = format!("\n-# {}", source_line(seat, sources.get(material)));
                room = room.checked_sub(length(&source))?;
                Some(source)
            });
            embed
                .fields
                .push((name, value.shortened(LONGEST_FIELD), false));
        }
        let others = craftables.len() - shown.len();
        if others > 0 {
            let count = others.to_string();
            embed.footer = Some(seat.said_with("rpg_craft_more", &[("count", &count)]));
        }

        let menu = (!choices.is_empty()).then(|| {
            let asked = Asked::one(
                Rpg::id(seat, CRAFT, &[]),
                seat.said("rpg_craft_select_placeholder"),
            );
            Component::menu(Menu::of_choices(asked, choices))
        });
        Ok(View::of_embeds(vec![embed])
            .with_rows(menu)
            .with_rows([home]))
    }
}

/// The name and the value of a recipe. `source` says where to find a material that lacks,
/// `None` when there is no room left for it.
fn field(
    seat: &Seat<'_>,
    craftable: &Craftable,
    mut source: impl FnMut(&str) -> Option<String>,
) -> (String, String) {
    let (recipe, made) = (&craftable.recipe, &craftable.made);
    let rarity = seat.emojis.rarity(&made.rarity);
    let mut value = seat.said_with(
        "rpg_craft_requirements",
        &[
            ("level", &recipe.level_required.to_string()),
            ("cost", &recipe.coin_cost.to_string()),
        ],
    );
    for material in &craftable.materials {
        let mark = if material.is_missing() { "❌" } else { "✅" };
        let (name, owned, asked) = (&material.name, material.owned, material.asked);
        value.push_str(&format!("\n{mark} {name} {owned}/{asked}"));
        if material.is_missing()
            && let Some(source) = source(name)
        {
            value.push_str(&source);
        }
    }
    (format!("{} {} {rarity}", made.emoji, made.name), value)
}

/// The creatures already fought are named, the others only counted.
fn source_line(seat: &Seat<'_>, sources: Option<&Sources>) -> String {
    let Some(sources) = sources else {
        return seat.said("rpg_craft_source_none");
    };
    let named = sources.known.iter().take(MOST_CREATURES);
    let mut parts: Vec<String> = named.cloned().collect();
    if sources.known.len() > MOST_CREATURES {
        parts.push(format!("+{}", sources.known.len() - MOST_CREATURES));
    }
    if sources.hidden > 0 {
        let count = sources.hidden.to_string();
        parts.push(seat.said_with("rpg_craft_source_hidden", &[("count", &count)]));
    }
    let line = seat.said_with("rpg_craft_source", &[("sources", &parts.join(", "))]);
    line.shortened(LONGEST_SOURCE)
}

fn choices(seat: &Seat<'_>, craftables: &[Craftable]) -> Vec<Choice> {
    let ready = craftables.iter().filter(|one| one.is_ready);
    ready
        .take(MOST_CHOICES)
        .map(|one| {
            let cost = one.recipe.coin_cost.to_string();
            let description = seat.said_with("rpg_craft_option_desc", &[("cost", &cost)]);
            Choice {
                label: cut_text(&one.made.name, LONGEST_LABEL).to_string(),
                value: one.recipe.id.clone(),
                description: description.as_description(),
                emoji: one.made.emoji.as_emoji(),
                is_chosen: false,
            }
        })
        .collect()
}

pub(super) async fn crafted(seat: &Seat<'_>, recipe_id: &str) -> Result<String, Stopped> {
    let (item, price) = craft(seat, recipe_id).await?;
    Ok(seat.said_with(
        "rpg_craft_success",
        &[
            ("emoji", &item.emoji),
            ("item", &item.name),
            ("cost", &price.to_string()),
        ],
    ))
}
