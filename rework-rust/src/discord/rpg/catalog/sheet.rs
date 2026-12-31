//! An item in full: each creature with its chance, the recipe with what the player already
//! has of it, and what the item helps to craft.
use super::{list::CatalogScreen, texts::CatalogTexts};
use crate::{bag_screens::item_texts::ItemTexts, workshop::CRAFT};
use base_discord::requests::messages::components::{Button, Component, Style};
use discord_game_screens::{GameIcons, GameText, Panel, Rpg, Screen, Seat, View, icons::colors};
use entities_games::rpg_item::Model as Item;
use guild_adventures::{
    bag_uses::contents,
    catalog::{Catalog, Needs, Sheet},
    workshop::crafting::owned_named,
};
use guild_progression::{players::Playing, refusals::Stopped};

const LONGEST_DESCRIPTION: usize = 400;
const LONGEST_SOURCES: usize = 1_400;
const LONGEST_LIST: usize = 800;
const MOST_LINES: usize = 12;
/// For a material the server has no item of.
const UNKNOWN: &str = "📦";

pub(super) struct ItemPage<'a> {
    pub(super) item_id: &'a str,
    /// Where in the catalog the sheet leads back.
    pub(super) back: CatalogScreen,
}

impl Screen for ItemPage<'_> {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let catalog = Catalog::of(seat).await?;
        let Some(sheet) = catalog.sheet(self.item_id) else {
            return Ok(self.back.laid_out(seat, &catalog));
        };
        let player = seat.player().await?;
        let bag = contents(seat.db(), &player).await?;

        let sections = [
            sources(seat, &sheet),
            sheet.recipe.as_ref().map(|needs| recipe(seat, needs, &bag)),
            used_in(seat, &sheet),
        ];
        let mut parts = vec![Component::text(head(seat, &sheet.entry.item, &bag))];
        for section in sections.into_iter().flatten() {
            parts.push(Component::separator(true));
            parts.push(Component::text(section));
        }

        let mut buttons = Vec::with_capacity(3);
        if sheet.recipe.is_some() {
            let looks = ("rpgCraft", "rpg_itembook_detail_to_craft");
            buttons.push(Rpg::button(seat, Style::Primary, looks, "nav", &[CRAFT]));
        }
        let back = seat.said("rpg_itembook_detail_back");
        let back = Button::new(Style::Secondary, self.back.id(seat), back);
        buttons.push(back.with_emoji(&seat.emojis.icon("rpgBag")));
        buttons.push(Rpg::home_button(seat));
        Ok(View::of_parts(colors::HUB, parts).with_rows([Component::buttons(buttons)]))
    }
}

fn head(seat: &Seat<'_>, item: &Item, bag: &[(Item, i32)]) -> String {
    let count = owned_named(bag, &item.name).to_string();
    let owned = seat.said_with("rpg_itembook_owned", &[("count", &count)]);
    let mut lines = vec![
        format!("## {} {}", item.emoji, item.name),
        format!("-# {} · {owned}", seat.kind_and_level(item)),
    ];
    if !item.description.is_empty() {
        let description = item.description.shortened(LONGEST_DESCRIPTION);
        lines.push(format!("*{description}*"));
    }
    let numbers = seat.numbers_of(item);
    if !numbers.is_empty() {
        lines.push(numbers);
    }
    lines.join("\n")
}

/// Where to get it, `None` when there is nothing to say.
fn sources(seat: &Seat<'_>, sheet: &Sheet<'_>) -> Option<String> {
    let entry = sheet.entry;
    let mut lines: Vec<String> = seat.mark_of(entry).into_iter().collect();
    if entry.is_sold {
        let price = entry.item.price.to_string();
        let emoji = seat.settings().currency_emoji.as_str();
        let values = [("price", price.as_str()), ("emoji", emoji)];
        let told = seat.said_with("rpg_itembook_detail_shop", &values);
        lines.push(format!("{} {told}", seat.emojis.icon("rpgShop")));
    }
    for (creature, chance) in sheet.drops.iter().take(MOST_LINES) {
        let icon = if creature.is_boss {
            "rpgBoss"
        } else {
            "rpgFight"
        };
        let told = seat.said_with(
            "rpg_itembook_detail_drop",
            &[
                ("level", &creature.level.to_string()),
                ("chance", &percent(*chance)),
            ],
        );
        let (icon, emoji, name) = (seat.emojis.icon(icon), &creature.emoji, &creature.name);
        lines.push(format!("{icon} {emoji} **{name}** · {told}"));
    }
    lines.extend(others(seat, sheet.drops.len()));
    lines.extend(seat.victories(entry, |names| names.join(", ")));
    if entry.is_in_campaign {
        let campaign = seat.said("rpg_itembook_campaign");
        lines.push(format!("{} {campaign}", seat.emojis.icon("rpgKey")));
    }
    if lines.is_empty() {
        return None;
    }
    let title = seat.said("rpg_itembook_detail_sources");
    let text = format!("### {title}\n{}", lines.join("\n"));
    Some(text.shortened(LONGEST_SOURCES))
}

fn recipe(seat: &Seat<'_>, needs: &Needs<'_>, bag: &[(Item, i32)]) -> String {
    let mut lines = vec![format!(
        "### {} {}",
        seat.emojis.icon("rpgCraft"),
        seat.said("rpg_itembook_detail_recipe"),
    )];
    for (material, emoji) in &needs.materials {
        let (name, asked) = (&material.item_name, material.quantity);
        let owned = owned_named(bag, name);
        let mark = if owned >= asked {
            seat.emojis.icon("success")
        } else {
            "▫️".to_string()
        };
        let emoji = emoji.unwrap_or(UNKNOWN);
        lines.push(format!("{mark} {emoji} **{name}** {owned}/{asked}"));
    }
    let level = needs.recipe.level_required;
    let level = seat.said_number("rpg_item_level_required", "level", level);
    lines.push(match needs.recipe.coin_cost {
        ..=0 => format!("-# {level}"),
        price => format!("-# {price} {} · {level}", seat.settings().currency_emoji),
    });
    lines.join("\n").shortened(LONGEST_LIST)
}

fn used_in(seat: &Seat<'_>, sheet: &Sheet<'_>) -> Option<String> {
    if sheet.used_in.is_empty() {
        return None;
    }
    let title = seat.said("rpg_itembook_detail_used_in");
    let mut lines = vec![format!("### {title}")];
    let shown = sheet.used_in.iter().take(MOST_LINES);
    lines.extend(
        shown.map(|(item, quantity)| format!("{} **{}** · ×{quantity}", item.emoji, item.name)),
    );
    lines.extend(others(seat, sheet.used_in.len()));
    Some(lines.join("\n").shortened(LONGEST_LIST))
}

/// How many lines aren't shown, `None` when all of them are.
fn others(seat: &Seat<'_>, count: usize) -> Option<String> {
    let others = count.checked_sub(MOST_LINES).filter(|others| *others > 0)?;
    let count = others.to_string();
    let told = seat.said_with("rpg_itembook_detail_more", &[("count", &count)]);
    Some(format!("-# {told}"))
}

/// Whole from ten up, else with a decimal when it has one.
fn percent(chance: f64) -> String {
    let percent = chance * 100.0;
    if percent >= 10.0 || percent.fract() == 0.0 {
        format!("{} %", percent.round())
    } else {
        format!("{percent:.1} %")
    }
}
