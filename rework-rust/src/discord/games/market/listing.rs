//! A listing in full, where it is bought or bid on: nothing is bought from the stall in one
//! press, before all of it was seen.
use runique::prelude::HashSet;

use super::{
    stall::StallScreen,
    texts::{MarketTexts, enchantments, lines, piece_name, purse, relative, seller_names},
};
use base_discord::requests::messages::components::{Button, Component, Style};
use discord_game_screens::{GameIcons, GameText, Screen, Seat, View, icons::colors};
use discord_rpg::bag_screens::item_texts::ItemTexts;
use discord_shared::{
    checks::failures::Failed,
    screens::forms::{Form, TextField},
};
use entities_settings::marketplace_listing::{ListingType, Model as Listing};
use guild_adventures::auction_house::{minimum_bid, stall::open_listing, suggested_price};
use guild_economy::marketplace::settings::MarketSettings;
use guild_progression::{
    players::Playing,
    refusals::{Refusal, Stopped},
};
use guild_rpg::characters::enchantments::cleaned;

const LONGEST_DESCRIPTION: usize = 400;
/// The field of the form.
pub const AMOUNT: &str = "montant";
pub const LONGEST_NUMBER: u16 = 12;

pub struct ListingScreen<'a> {
    pub listing_id: &'a str,
    pub back: StallScreen,
}

/// The least offer the listing takes now.
fn least_bid(seat: &Seat<'_>, listing: &Listing) -> i32 {
    minimum_bid(listing, &MarketSettings::from(seat.settings().clone()))
}

impl Screen for ListingScreen<'_> {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let (db, data_id) = (seat.db(), seat.data_id());
        let Some((listing, item)) = open_listing(db, data_id, self.listing_id).await? else {
            let stall = self.back.draw(seat).await?;
            return Ok(stall.with_note(&seat.said("mkt_listing_gone")));
        };
        let average = suggested_price(db, data_id, &item, listing.upgrade);
        let (average, purse) = runique::tokio::try_join!(average, purse(seat))?;
        let balance = purse.map_or(0, |(balance, _)| balance);
        let seller = listing.seller_id.as_str();
        let names = seller_names(seat, HashSet::from([seller])).await;
        let seller = names.get(seller).map_or(seller, String::as_str);

        let mut kind = format!("-# {}", seat.rarity_and_kind(&item));
        if item.level_required > 0 {
            let level = seat.said_number("rpg_item_level_required", "level", item.level_required);
            kind.push_str(&format!(" · {level}"));
        }
        let description = item.description.shortened(LONGEST_DESCRIPTION);
        let name = piece_name(Some(&item), listing.upgrade);
        let about = lines(vec![
            format!("## {name} ×{}", listing.quantity),
            kind,
            if description.is_empty() {
                description
            } else {
                format!("*{description}*")
            },
            seat.numbers_of(&item),
            enchantments(&cleaned(&listing.enchants)),
        ]);

        let is_auction = listing.kind == ListingType::Auction;
        let buyout = listing.buyout_price.filter(|price| *price > 0);
        let least = least_bid(seat, &listing);
        // An offer that reaches the price that ends the auction is a purchase.
        let may_bid = buyout.is_none_or(|price| least < price);
        let mean = (average.sales > 0).then(|| {
            let price = average.unit_price.saturating_mul(listing.quantity);
            let values = [
                ("price", price.to_string()),
                ("emoji", seat.settings().currency_emoji.clone()),
                ("count", average.sales.to_string()),
            ];
            seat.said_values("mkt_detail_average", values)
        });
        let when = relative(listing.expires_at);
        let prices = lines(vec![
            seat.price_of(&listing),
            if is_auction && may_bid {
                seat.said_coins("mkt_detail_min_bid", "min", least)
            } else {
                String::new()
            },
            buyout.map_or_else(String::new, |price| {
                seat.said_coins("mkt_detail_buyout", "price", price)
            }),
            mean.unwrap_or_default(),
            format!(
                "{} · {}",
                seat.said_with("mkt_listing_seller", &[("seller", seller)]),
                seat.said_with("mkt_listing_expires", &[("when", &when)]),
            ),
            format!(
                "-# {}",
                seat.said_coins("mkt_detail_balance", "balance", balance)
            ),
        ]);
        let mut parts = vec![
            Component::text(about),
            Component::separator(true),
            Component::text(prices),
        ];

        let id = |action: &str| self.back.id_for(seat, action, Some(&listing.id));
        let is_leading = listing.bidder_id.as_deref() == Some(seat.user_id());
        let mut buttons = Vec::with_capacity(3);
        if listing.seller_id == seat.user_id() {
            let label = seat.said("mkt_btn_withdraw");
            buttons.push(Button::new(Style::Danger, id("cancel"), label));
        } else {
            if is_auction {
                let label = seat.said_number("mkt_btn_bid_amount", "min", least);
                let bid = Button::new(Style::Primary, id("bidopen"), label).with_emoji("🔨");
                buttons.push(bid.disabled(!may_bid || is_leading));
            }
            let price = if is_auction {
                buyout
            } else {
                Some(listing.price)
            };
            if let Some(price) = price {
                // Who leads gets their bid back as they buy.
                let own_bid = listing.current_bid.filter(|_| is_leading).unwrap_or(0);
                let funds = balance.saturating_add(own_bid);
                let label = seat.said_number("mkt_btn_confirm_buy", "price", price);
                let buy = Button::new(Style::Success, id("buy"), label)
                    .with_emoji(&seat.emojis.icon("coins"));
                buttons.push(buy.disabled(funds < price));
            }
        }
        buttons.push(self.back.back_button(seat));
        if is_leading {
            let leading = seat.said("mkt_detail_you_lead");
            parts.push(Component::text(format!("-# {leading}")));
        }
        Ok(View::of_parts(colors::TRADE, parts).with_rows([Component::buttons(buttons)]))
    }
}

impl ListingScreen<'_> {
    /// Asks how much to bid.
    pub async fn open_bid(&self, seat: &Seat<'_>) -> Result<(), Failed> {
        let known = open_listing(seat.db(), seat.data_id(), self.listing_id).await?;
        let auction = known.filter(|(listing, _)| listing.kind == ListingType::Auction);
        let Some((listing, _)) = auction else {
            return seat
                .refuse(Refusal::of("mkt_listing_gone", &[]).into())
                .await;
        };
        let least = least_bid(seat, &listing).to_string();
        let id = self.back.id_for(seat, "bidsubmit", Some(self.listing_id));
        let field = TextField::line(AMOUNT)
            .at_most(LONGEST_NUMBER)
            .holding(&least);
        let form = Form::new(id, seat.said_label("mkt_modal_bid_title", &[])).with(
            seat.said_label("mkt_modal_bid_amount", &[("min", &least)]),
            field,
        );
        seat.call.open_form(&form).await
    }
}
