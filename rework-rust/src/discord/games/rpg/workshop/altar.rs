//! The altar. A scroll is put in two steps, the scroll then the piece: some of them go on
//! several pieces.
use super::{ENGRAVE, ERASE, PICK};
use crate::bag_screens::item_texts::{ItemTexts, enchantment_name};
use base_discord::requests::messages::{
    Embed,
    components::{Button, Component, Style},
    menus::{Asked, Choice, Menu},
};
use base_writing::sent_values::cut_text;
use discord_game_screens::{GameIcons, GameText, Panel, Rpg, Screen, Seat, View, icons::colors};
use guild_adventures::workshop::{
    WornPiece,
    altar::{Scroll, altar, engrave, erase},
    enchantments::capacity,
};
use guild_progression::{
    players::{Playing, slots::Slot},
    refusals::Stopped,
};

const MOST_CHOICES: usize = 25;
const LONGEST_LABEL: usize = 100;
const LONGEST_NAME: usize = 60;

#[derive(Clone, Copy, Debug, Default)]
pub struct AltarScreen<'a> {
    /// The scroll to put, once one is chosen.
    pub chosen: Option<&'a str>,
}

impl Screen for AltarScreen<'_> {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let home = Rpg::home_row(seat);
        let player = seat.player().await?;
        let altar = altar(seat, &player).await?;
        let mut embed = Embed {
            title: seat.said("rpg_enchant_title"),
            description: Some(seat.said_number("rpg_enchant_desc", "balance", player.balance)),
            color: colors::CRAFT,
            ..Embed::default()
        };
        if altar.pieces.is_empty() {
            embed.description = Some(seat.said("rpg_enchant_nothing_equipped"));
            return Ok(View::of_embeds(vec![embed]).with_rows([home]));
        }
        embed.fields = altar.pieces.iter().map(|one| piece(seat, one)).collect();
        if altar.scrolls.is_empty() {
            let title = seat.said("rpg_enchant_field_scrolls");
            let none = seat.said("rpg_enchant_no_scroll");
            embed.fields.push((title, none, false));
            return Ok(View::of_embeds(vec![embed]).with_rows([home]));
        }

        let mut rows = vec![self.scrolls_row(seat, &altar.scrolls)];
        let mut scrolls = altar.scrolls.iter();
        let chosen = scrolls.find(|scroll| Some(scroll.item.id.as_str()) == self.chosen);
        if let Some(scroll) = chosen {
            let title = seat.said("rpg_enchant_field_selected");
            embed.fields.push((title, chosen_text(seat, scroll), false));
            let targets = altar.pieces.iter().filter(|piece| scroll.fits(piece));
            let buttons: Vec<Button> = targets
                .map(|piece| target(seat, scroll, piece, player.balance))
                .collect();
            if buttons.is_empty() {
                let title = seat.said("rpg_enchant_field_target");
                let none = seat.said("rpg_enchant_no_target");
                embed.fields.push((title, none, false));
            } else {
                rows.push(Component::buttons(buttons));
            }
        }
        rows.extend(erasing_row(seat, &altar.pieces, player.balance));
        rows.push(home);
        Ok(View::of_embeds(vec![embed]).with_rows(rows))
    }
}

impl AltarScreen<'_> {
    fn scrolls_row(&self, seat: &Seat<'_>, scrolls: &[Scroll]) -> Component {
        let choices = scrolls.iter().take(MOST_CHOICES).map(|scroll| {
            let label = format!("{} (x{})", scroll.item.name, scroll.quantity);
            let description = seat.said_with(
                "rpg_enchant_scroll_option",
                &[
                    ("cost", &scroll.price().to_string()),
                    ("chance", &percent(scroll)),
                ],
            );
            Choice {
                label: cut_text(&label, LONGEST_LABEL).to_string(),
                value: scroll.item.id.clone(),
                description: description.as_description(),
                emoji: scroll.item.emoji.as_emoji(),
                is_chosen: Some(scroll.item.id.as_str()) == self.chosen,
            }
        });
        let asked = Asked::one(
            Rpg::id(seat, PICK, &[]),
            seat.said("rpg_enchant_select_placeholder"),
        );
        Component::menu(Menu::of_choices(asked, choices.collect()))
    }
}

fn percent(scroll: &Scroll) -> String {
    (scroll.chance() * 100.0).round().to_string()
}

/// A piece, its enchantments and the slots left for more.
fn piece(seat: &Seat<'_>, piece: &WornPiece) -> (String, String, bool) {
    let item = &piece.item;
    let placed = &piece.progression.enchantments;
    let capacity = capacity(&item.rarity);
    let free = seat.said("rpg_enchant_free_slot");
    let free = std::iter::repeat_n(free, capacity.saturating_sub(placed.len()));
    let used = seat.said_with(
        "rpg_enchant_capacity",
        &[
            ("used", &placed.len().to_string()),
            ("total", &capacity.to_string()),
        ],
    );
    let lines = placed.iter().map(enchantment_name);
    let lines: Vec<String> = lines.chain(free).chain([used]).collect();
    let rarity = seat.emojis.rarity(&item.rarity);
    let name = format!("{} {} {rarity}", item.emoji, item.name);
    (name, lines.join("\n"), false)
}

fn chosen_text(seat: &Seat<'_>, scroll: &Scroll) -> String {
    seat.said_with(
        "rpg_enchant_selected_value",
        &[
            ("emoji", scroll.enchantment.emoji),
            ("name", scroll.enchantment.name),
            ("tier", &scroll.tier.to_string()),
            ("description", scroll.enchantment.description),
            ("cost", &scroll.price().to_string()),
            ("chance", &percent(scroll)),
        ],
    )
}

fn target(seat: &Seat<'_>, scroll: &Scroll, piece: &WornPiece, balance: i32) -> Button {
    let id = Rpg::id(seat, ENGRAVE, &[piece.slot.key(), &scroll.item.id]);
    Button::new(Style::Primary, id, cut_text(&piece.item.name, LONGEST_NAME))
        .with_emoji(&seat.emojis.icon("rpgEnchant"))
        .disabled(balance < scroll.price())
}

/// The enchantments to take off, `None` without any.
fn erasing_row(seat: &Seat<'_>, pieces: &[WornPiece], balance: i32) -> Option<Component> {
    let placed = pieces.iter().flat_map(|piece| {
        let placed = piece.progression.enchantments.iter();
        placed.map(move |enchantment| (piece, enchantment))
    });
    let choices = placed.take(MOST_CHOICES).map(|(piece, enchantment)| {
        let label = format!("{} - {}", enchantment_name(enchantment), piece.item.name);
        let id = enchantment["id"].as_str().unwrap_or_default();
        Choice {
            label: cut_text(&label, LONGEST_LABEL).to_string(),
            value: format!("{}:{id}", piece.slot.key()),
            ..Choice::default()
        }
    });
    let choices: Vec<Choice> = choices.collect();
    if choices.is_empty() {
        return None;
    }
    let price = seat.rule("disenchantCost");
    let asked = Asked {
        disabled: balance < price,
        ..Asked::one(
            Rpg::id(seat, ERASE, &[]),
            seat.said_number("rpg_enchant_remove_placeholder", "cost", price),
        )
    };
    Some(Component::menu(Menu::of_choices(asked, choices)))
}

pub(super) async fn engraved(
    seat: &Seat<'_>,
    slot: Slot,
    scroll_id: &str,
) -> Result<String, Stopped> {
    let engraved = engrave(seat, slot, scroll_id).await?;
    let scroll = &engraved.scroll;
    Ok(if engraved.has_taken {
        seat.said_with(
            "rpg_enchant_success",
            &[
                ("emoji", scroll.enchantment.emoji),
                ("enchant", scroll.enchantment.name),
                ("tier", &scroll.tier.to_string()),
                ("item", &engraved.piece.item.name),
            ],
        )
    } else {
        seat.said_with(
            "rpg_enchant_failure",
            &[
                ("scroll", &scroll.item.name),
                ("cost", &engraved.price.to_string()),
            ],
        )
    })
}

pub(super) async fn erased(
    seat: &Seat<'_>,
    slot: Slot,
    enchantment_id: &str,
) -> Result<String, Stopped> {
    let (piece, enchantment, price) = erase(seat, slot, enchantment_id).await?;
    Ok(seat.said_with(
        "rpg_enchant_removed",
        &[
            ("enchant", enchantment.name),
            ("item", &piece.item.name),
            ("cost", &price.to_string()),
        ],
    ))
}
