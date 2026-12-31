//! The black market: what the hooded seller offers this member, and them alone.
use super::BUY_OFFER;
use base_discord::requests::messages::{
    Embed,
    components::Component,
    menus::{Asked, Choice, Menu},
};
use base_writing::sent_values::{cut_text, length};
use discord_game_screens::{GameIcons, GameText, Panel, Rpg, Screen, Seat, View};
use discord_shared::screens::{embeds, panels::DARK};
use guild_adventures::black_market::{Market, Offered, market, offers};
use guild_progression::{players::Playing, refusals::Stopped};

const LONGEST_FIELD: usize = 1_024;
const LONGEST_LABEL: usize = 100;
const MOST_CHOICES: usize = 25;
/// What a message may hold is 4000 characters: some is kept for its title, and for the note
/// a purchase adds.
const MOST_TEXT: usize = 3_600 - 220;

pub struct BlackMarketScreen;

impl Screen for BlackMarketScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let home = Rpg::home_row(seat);
        let opening = match market(seat).await? {
            Market::Open(opening) => opening,
            Market::Off => {
                let title = seat.said("rpg_blackmarket_disabled_title");
                let why = seat.said("rpg_blackmarket_disabled_desc");
                let embed = embeds::failure(seat.call.lang, &title, why).await;
                return Ok(View::of_embeds(vec![embed]).with_rows([home]));
            }
            // That an opening is planned is told, never when: it is a surprise.
            Market::Closed { is_planned } => {
                let mut told = seat.said("rpg_blackmarket_closed_desc");
                if is_planned {
                    told.push('\n');
                    told.push_str(&seat.said("rpg_blackmarket_closed_scheduled"));
                }
                let embed = Embed {
                    title: seat.said("rpg_blackmarket_closed_title"),
                    description: Some(told),
                    color: DARK,
                    ..Embed::default()
                };
                return Ok(View::of_embeds(vec![embed]).with_rows([home]));
            }
        };

        let player = seat.player().await?;
        let offers = offers(seat, &opening).await?;
        let closes = format!("<t:{}:R>", opening.closes_at.and_utc().timestamp());
        let description = seat.said_with(
            "rpg_blackmarket_desc",
            &[
                ("closes", &closes),
                ("balance", &player.balance.to_string()),
                ("emoji", &seat.settings().currency_emoji),
            ],
        );
        let listed = if offers.is_empty() {
            seat.said("rpg_blackmarket_empty_desc")
        } else {
            let lines: Vec<String> = offers.iter().map(|offered| line(seat, offered)).collect();
            cut_text(&lines.join("\n\n"), LONGEST_FIELD).to_string()
        };
        let title = seat.said("rpg_blackmarket_title");
        let field = seat.said("rpg_blackmarket_field_offers");
        let placeholder = seat.said("rpg_blackmarket_select_placeholder");
        let back = seat.said(Rpg::HOME_LABEL);
        let written = [&title, &description, &field, &listed, &placeholder, &back];
        let written: usize = written.into_iter().map(|text| length(text)).sum();
        let choices = choices(seat, &offers, MOST_TEXT.saturating_sub(written));

        let embed = Embed {
            title,
            description: Some(description),
            color: DARK,
            fields: vec![(field, listed, false)],
            ..Embed::default()
        };
        let menu = (!choices.is_empty()).then(|| {
            let asked = Asked::one(Rpg::id(seat, BUY_OFFER, &[]), placeholder);
            Component::menu(Menu::of_choices(asked, choices))
        });
        Ok(View::of_embeds(vec![embed])
            .with_rows(menu)
            .with_rows([home]))
    }
}

fn line(seat: &Seat<'_>, (offer, item): &Offered) -> String {
    seat.said_with(
        "rpg_blackmarket_offer_line",
        &[
            ("emoji", &item.emoji),
            ("name", &item.name),
            ("rarity", &seat.emojis.rarity(&item.rarity)),
            ("base", &item.price.to_string()),
            ("price", &offer.price.to_string()),
            ("discount", &offer.discount.to_string()),
            ("left", &(offer.stock - offer.purchased).to_string()),
            ("stock", &offer.stock.to_string()),
        ],
    )
}

/// The offers that are left, within `room` characters: their descriptions go first, the
/// last offers only then.
fn choices(seat: &Seat<'_>, offers: &[Offered], room: usize) -> Vec<Choice> {
    let left = offers
        .iter()
        .filter(|(offer, _)| offer.purchased < offer.stock);
    let mut choices: Vec<Choice> = left
        .take(MOST_CHOICES)
        .map(|(offer, item)| {
            let description = seat.said_with(
                "rpg_blackmarket_option_desc",
                &[
                    ("price", &offer.price.to_string()),
                    ("discount", &offer.discount.to_string()),
                    ("left", &(offer.stock - offer.purchased).to_string()),
                ],
            );
            Choice {
                label: format!("{} · {} 🪙", item.name, offer.price).shortened(LONGEST_LABEL),
                value: offer.id.clone(),
                description: description.as_description(),
                emoji: item.emoji.as_emoji(),
                is_chosen: false,
            }
        })
        .collect();
    let described = choices.iter().map(|choice| {
        let description = choice.description.as_deref().unwrap_or_default();
        length(&choice.label) + length(description)
    });
    if described.sum::<usize>() > room {
        let mut used = 0;
        choices.retain_mut(|choice| {
            choice.description = None;
            used += length(&choice.label);
            used <= room
        });
    }
    choices
}
