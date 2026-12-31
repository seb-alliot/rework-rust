//! The forge: what the next level of each piece worn costs, and its chance.
use super::UPGRADE;
use base_discord::requests::messages::{
    Embed,
    components::{Button, Component, Style},
};
use base_writing::sent_values::cut_text;
use discord_game_screens::{GameIcons, Panel, Rpg, Screen, Seat, View, icons::colors};
use guild_adventures::workshop::forge::{HIGHEST_LEVEL, forge, quotes};
use guild_progression::{
    players::{Playing, slots::Slot},
    refusals::Stopped,
};

const LONGEST_NAME: usize = 40;

pub struct ForgeScreen;

impl Screen for ForgeScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let home = Rpg::home_row(seat);
        let player = seat.player().await?;
        let quotes = quotes(seat, &player).await?;
        let description = if quotes.is_empty() {
            seat.said("rpg_forge_nothing_equipped")
        } else {
            seat.said_with(
                "rpg_forge_desc",
                &[
                    ("max", &HIGHEST_LEVEL.to_string()),
                    ("balance", &player.balance.to_string()),
                ],
            )
        };
        let fields = quotes.iter().map(|quote| {
            let item = &quote.piece.item;
            let name = format!("{} {} (+{})", item.emoji, item.name, quote.level());
            let value = if quote.is_at_the_top() {
                seat.said("rpg_forge_maxed")
            } else {
                let chance = (quote.chance * 100.0).round();
                seat.said_with(
                    "rpg_forge_quote",
                    &[
                        ("cost", &quote.price.to_string()),
                        ("chance", &chance.to_string()),
                    ],
                )
            };
            (name, value, false)
        });
        let embed = Embed {
            title: seat.said("rpg_forge_title"),
            description: Some(description),
            color: colors::CRAFT,
            fields: fields.collect(),
            ..Embed::default()
        };

        let anvil = seat.emojis.icon("rpgForge");
        let buttons = quotes.iter().map(|quote| {
            let id = Rpg::id(seat, UPGRADE, &[quote.piece.slot.key()]);
            let name = cut_text(&quote.piece.item.name, LONGEST_NAME);
            Button::new(Style::Primary, id, format!("{name} +{}", quote.level()))
                .with_emoji(&anvil)
                .disabled(quote.is_at_the_top() || player.balance < quote.price)
        });
        let buttons: Vec<Button> = buttons.collect();
        let row = (!buttons.is_empty()).then(|| Component::buttons(buttons));
        Ok(View::of_embeds(vec![embed])
            .with_rows(row)
            .with_rows([home]))
    }
}

pub(super) async fn forged(seat: &Seat<'_>, slot: Slot) -> Result<String, Stopped> {
    let (quote, has_worked) = forge(seat, slot).await?;
    let item = &quote.piece.item;
    let (text, number) = if has_worked {
        ("rpg_forge_success", ("level", quote.level() + 1))
    } else {
        ("rpg_forge_failure", ("cost", quote.price))
    };
    let (name, number) = (number.0, number.1.to_string());
    let values = [
        ("emoji", item.emoji.as_str()),
        ("item", item.name.as_str()),
        (name, number.as_str()),
    ];
    Ok(seat.said_with(text, &values))
}
