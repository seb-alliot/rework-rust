//! The sheet of an item for sale: what it does, what it costs, how many can be bought.
use super::{
    BUY,
    shop::ShopScreen,
    stall::{Led, Stall, Stalls},
};
use crate::bag_screens::{comparison::Compares, item_texts::ItemTexts};
use base_discord::requests::messages::{
    Embed,
    components::{Button, Component, Style},
};
use discord_game_screens::{GameIcons, GameText, Panel, Rpg, Screen, Seat, View, icons::colors};
use guild_adventures::shops::{MOST_AT_ONCE, discounted};
use guild_progression::{
    players::{Playing, bag::Bag, copies::Progression},
    refusals::Stopped,
};

const QUANTITIES: [i32; 3] = [1, 5, 10];
const LONGEST_TITLE: usize = 256;
const LONGEST_DESCRIPTION: usize = 2_000;
/// Discord wants a name for each field: this one shows nothing.
const NO_NAME: &str = "\u{200b}";

pub(super) struct ItemForSale<'a> {
    pub(super) item_id: &'a str,
    pub(super) back: ShopScreen,
}

impl Screen for ItemForSale<'_> {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let stall = seat.stall().await?;
        let Stall {
            player,
            items,
            discount,
        } = &stall;
        // It may have left the shop since the screen was shown.
        let Some(item) = items.iter().find(|item| item.id == self.item_id) else {
            return self.back.draw(seat).await;
        };
        let owned = player.held(seat.db(), &item.id).await?.quantity;
        let price = discounted(item.price, *discount);
        let affordable = if price > 0 {
            player.balance.div_euclid(price)
        } else {
            MOST_AT_ONCE
        };

        let rarity = seat.emojis.rarity(&item.rarity);
        let title = format!(
            "{} {} {rarity}",
            seat.emojis.item_kind(&item.kind),
            item.name
        );
        let currency = &seat.settings().currency_emoji;
        let effects = seat.effects_of(item);
        let effects = if effects.is_empty() {
            seat.said("rpg_shop_detail_no_stats")
        } else {
            effects
        };
        let mut fields = vec![
            (
                seat.said("rpg_shop_detail_price"),
                seat.price_of(item, *discount),
                true,
            ),
            (
                seat.said("rpg_shop_detail_balance"),
                format!("**{}** {currency}", player.balance),
                true,
            ),
            (
                seat.kind_label(&item.kind),
                if rarity.is_empty() {
                    "-".to_string()
                } else {
                    rarity
                },
                true,
            ),
            (seat.said("rpg_shop_detail_stats"), effects, false),
        ];
        // A copy fresh from the shop was never forged.
        let blank = Progression::default();
        fields.extend(seat.comparison(player, item, &blank).await?);

        let mut notes = Vec::with_capacity(2);
        if owned > 0 {
            let told = seat.said_number("rpg_shop_owned", "count", owned);
            notes.push(told.without_lead().to_string());
        }
        notes.push(if affordable > 0 {
            let most = Ord::min(affordable, MOST_AT_ONCE);
            seat.said_number("rpg_shop_detail_max_qty", "count", most)
        } else {
            let missing = price.saturating_sub(player.balance).to_string();
            let values = [("missing", missing.as_str()), ("emoji", currency.as_str())];
            seat.said_with("rpg_shop_detail_cannot_afford", &values)
        });
        fields.push((NO_NAME.to_string(), notes.join("\n"), false));

        let description = item.description.trim();
        let embed = Embed {
            title: title.shortened(LONGEST_TITLE),
            description: (!description.is_empty())
                .then(|| description.shortened(LONGEST_DESCRIPTION)),
            color: colors::TRADE,
            fields,
            ..Embed::default()
        };
        Ok(View::of_embeds(vec![embed]).with_rows(self.rows(seat, affordable)))
    }
}

impl ItemForSale<'_> {
    fn rows(&self, seat: &Seat<'_>, affordable: i32) -> [Component; 2] {
        let buy = |quantity: i32, style: Style, label: &str, icon: &str| {
            let about = [self.item_id, &quantity.to_string()];
            let id = self.back.id_for(seat, BUY, &about);
            Button::new(style, id, seat.said_number(label, "qty", quantity))
                .with_emoji(&seat.emojis.icon(icon))
                .disabled(affordable < quantity)
        };
        let mut buttons: Vec<Button> = QUANTITIES
            .into_iter()
            .map(|quantity| {
                let style = if quantity == 1 {
                    Style::Success
                } else {
                    Style::Secondary
                };
                buy(quantity, style, "rpg_shop_buy_qty", "rpgShop")
            })
            .collect();
        // Everything they can afford, unless a button beside says the same.
        let most = Ord::min(affordable, MOST_AT_ONCE);
        if most > 1 && !QUANTITIES.contains(&most) {
            buttons.push(buy(most, Style::Primary, "rpg_shop_buy_max", "coins"));
        }
        let back = Button::new(
            Style::Secondary,
            self.back.id(seat),
            seat.said("rpg_shop_back_to_shop"),
        )
        .with_emoji(&seat.emojis.icon("rpgPrev"));
        [
            Component::buttons(buttons),
            Component::buttons(vec![back, Rpg::home_button(seat)]),
        ]
    }
}
