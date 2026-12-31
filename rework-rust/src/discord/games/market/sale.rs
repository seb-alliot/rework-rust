//! Putting a piece on sale: which one, then how, then for how much.
use super::{
    Market,
    listing::LONGEST_NUMBER,
    stall::StallScreen,
    texts::{MarketTexts, enchantments, lines, piece_name},
};
use base_discord::requests::messages::{
    components::{Button, Component, Style},
    menus::{Asked, Choice, Menu},
};
use discord_game_screens::{
    GameIcons, GameText, Panel, Piece, Route, Screen, Seat, View, icons::colors,
};
use discord_rpg::bag_screens::{item_texts::ItemTexts, pages::Paged};
use discord_shared::{
    checks::failures::Failed,
    screens::forms::{Form, TextField},
    sending::calls::FormCall,
};
use entities_settings::marketplace_listing::ListingType;
use guild_adventures::auction_house::{Lot, Sellable, put_up, sellable_pieces, suggested_price};
use guild_economy::marketplace::settings::MarketSettings;
use guild_progression::{
    players::Playing,
    refusals::{Refusal, Stopped},
};

/// As many as a menu holds.
const ON_A_PAGE: usize = 25;
const LONGEST_CHOICE: usize = 100;
const USUAL_HOURS: i32 = 24;
/// The greatest whole number JavaScript writes, which the fields took.
const GREATEST: i64 = (1 << 53) - 1;

/// The fields of the form.
const PRICE: &str = "prix";
const BUYOUT: &str = "achat";
const QUANTITY: &str = "quantite";
const HOURS: &str = "duree";

/// How the buttons name an auction, and a sale at a price.
const AUCTION: &str = "A";
const FIXED: &str = "F";

/// The piece a button or a choice names.
fn found<'a>(pieces: &'a [Sellable], named: Option<Piece<'_>>) -> Option<&'a Sellable> {
    let named = named?;
    pieces.iter().find(|piece| piece_of(piece) == named)
}

fn piece_of(sellable: &Sellable) -> Piece<'_> {
    match &sellable.copy_id {
        Some(copy_id) => Piece::Copy(copy_id),
        None => Piece::Plain(&sellable.item.id),
    }
}

fn gone() -> Stopped {
    Refusal::of("mkt_sell_gone", &[]).into()
}

/// A positive whole number, spaces and marks of the thousands left out.
pub fn typed_number(typed: &str) -> Option<i64> {
    let is_mark = |c: char| c.is_whitespace() || "_.,'".contains(c);
    let digits: String = typed.chars().filter(|c| !is_mark(*c)).collect();
    if !digits.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let number = digits.parse().ok()?;
    (1..=GREATEST).contains(&number).then_some(number)
}

/// Which piece to sell.
pub struct PickScreen {
    pub page: i32,
}

impl Screen for PickScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let pieces = sellable_pieces(seat).await?;
        let page = pieces.page(self.page, ON_A_PAGE);
        let icon = seat.emojis.icon("rpgSell");
        let title = seat.said("mkt_sell_title");
        let told = seat.said(if pieces.is_empty() {
            "mkt_sell_nothing"
        } else {
            "mkt_sell_pick_desc"
        });
        let parts = vec![Component::text(format!("## {icon} {title}\n{told}"))];

        let mut rows = Vec::with_capacity(2);
        if !page.shown.is_empty() {
            let choices = page.shown.iter().map(|piece| {
                let (item, progression) = (&piece.item, &piece.progression);
                let forged = match progression.upgrade {
                    ..=0 => String::new(),
                    level => format!(" +{level}"),
                };
                let mut about = seat.kind_label(&item.kind);
                let enchantments = enchantments(&progression.enchantments);
                if !enchantments.is_empty() {
                    about = format!("{about} · {enchantments}");
                }
                let named = piece_of(piece);
                Choice {
                    label: format!("{}{forged} ×{}", item.name, piece.count)
                        .shortened(LONGEST_CHOICE),
                    value: format!("{}:{}", named.item_part(), named.copy_part()),
                    description: about.as_description(),
                    emoji: item.emoji.as_emoji(),
                    is_chosen: false,
                }
            });
            let asked = Asked::one(
                Market::id(seat, "sellsel", &[]),
                seat.said("mkt_sell_placeholder"),
            );
            rows.push(Component::menu(Menu::of_choices(asked, choices.collect())));
        }
        let mut buttons = Vec::with_capacity(3);
        if page.count > 1 {
            let turning = |page: i32, label: &str| {
                let id = Market::id(seat, "sellpick", &[&page.to_string()]);
                Button::new(Style::Secondary, id, seat.said(label))
            };
            let (before, after) = (page.number - 1, page.number + 1);
            buttons.push(turning(before, "rpg_shop_prev").disabled(before < 0));
            buttons.push(turning(after, "rpg_shop_next").disabled(after >= page.count));
        }
        buttons.push(Market::home_button(seat));
        rows.push(Component::buttons(buttons));
        Ok(View::of_parts(colors::TRADE, parts).with_rows(rows))
    }
}

/// How to sell the piece chosen, and what it usually goes for.
pub struct SetupScreen<'a> {
    pub piece: Option<Piece<'a>>,
}

impl Screen for SetupScreen<'_> {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let pieces = sellable_pieces(seat).await?;
        let Some(piece) = found(&pieces, self.piece) else {
            let pick = PickScreen { page: 0 }.draw(seat).await?;
            return Ok(pick.with_note(&seat.said("mkt_sell_gone")));
        };
        let (item, progression) = (&piece.item, &piece.progression);
        let upgrade = progression.upgrade;
        let suggested = suggested_price(seat.db(), seat.data_id(), item, upgrade).await?;
        let available = seat.said_number("mkt_sell_available", "count", piece.count);
        let about = lines(vec![
            format!("## {}", piece_name(Some(item), upgrade)),
            format!("-# {} · {available}", seat.rarity_and_kind(item)),
            seat.numbers_of(item),
            enchantments(&progression.enchantments),
        ]);
        let values = [
            ("price", suggested.unit_price.to_string()),
            ("emoji", seat.settings().currency_emoji.clone()),
            ("count", suggested.sales.to_string()),
        ];
        let price = if suggested.sales > 0 {
            "mkt_sell_suggested_market"
        } else {
            "mkt_sell_suggested_shop"
        };
        let mut parts = vec![
            Component::text(about),
            Component::separator(true),
            Component::text(seat.said_values(price, values)),
        ];
        let tax = seat.settings().marketplace_tax_percent;
        if tax > 0 {
            let told = seat.said_number("mkt_sell_tax", "percent", tax);
            parts.push(Component::text(format!("-# {told}")));
        }

        let named = piece_of(piece);
        let sell = |how: &str| {
            let rest = [how, named.item_part(), named.copy_part()];
            Market::id(seat, "sellopen", &rest)
        };
        let fixed = seat.said("mkt_btn_sell_fixed");
        let auction = seat.said("mkt_btn_sell_auction");
        let back = ("rpgBack", "mkt_btn_back");
        let buttons = Component::buttons(vec![
            Button::new(Style::Success, sell(FIXED), fixed)
                .with_emoji(&seat.emojis.icon("rpgShop")),
            Button::new(Style::Primary, sell(AUCTION), auction).with_emoji("🔨"),
            Market::button(seat, Style::Secondary, back, "sellpick", &["0"]),
        ]);
        Ok(View::of_parts(colors::TRADE, parts).with_rows([buttons]))
    }
}

/// Asks for how much, filled in with what the piece usually goes for.
pub async fn open_form(seat: &Seat<'_>, route: &Route<'_>) -> Result<(), Failed> {
    let pieces = sellable_pieces(seat).await?;
    let Some(piece) = found(&pieces, Piece::read(route.part(1), route.part(2))) else {
        return seat.refuse(gone()).await;
    };
    let upgrade = piece.progression.upgrade;
    let suggested = suggested_price(seat.db(), seat.data_id(), &piece.item, upgrade).await?;
    let rules = MarketSettings::from(seat.settings().clone());
    let price = Ord::max(rules.market_min_unit_price, suggested.unit_price);
    let price = Ord::min(rules.market_max_unit_price, price);

    let is_auction = route.part(0) == Some(AUCTION);
    let (how, title, asked) = if is_auction {
        (AUCTION, "mkt_modal_auction_title", "mkt_modal_start_price")
    } else {
        (FIXED, "mkt_modal_fixed_title", "mkt_modal_unit_price")
    };
    let named = piece_of(piece);
    let rest = [how, named.item_part(), named.copy_part()];
    let id = Market::id(seat, "sellsubmit", &rest);
    let field = TextField::line(PRICE)
        .at_most(LONGEST_NUMBER)
        .holding(price.to_string());
    let mut form =
        Form::new(id, seat.said_label(title, &[])).with(seat.said_label(asked, &[]), field);
    if is_auction {
        let field = TextField::line(BUYOUT).optional().at_most(LONGEST_NUMBER);
        form = form.with(seat.said_label("mkt_modal_buyout", &[]), field);
    }
    // A forged copy is sold alone.
    if piece.copy_id.is_none() && piece.count > 1 {
        let most = piece.count.to_string();
        let field = TextField::line(QUANTITY).at_most(6).holding("1");
        form = form.with(
            seat.said_label("mkt_modal_quantity", &[("max", &most)]),
            field,
        );
    }
    let most = rules.market_max_duration_hours;
    let hours = Ord::min(USUAL_HOURS, most).to_string();
    let field = TextField::line(HOURS).at_most(3).holding(hours);
    let most = most.to_string();
    let form = form.with(
        seat.said_label("mkt_modal_duration", &[("max", &most)]),
        field,
    );
    seat.call.open_form(&form).await
}

/// Puts on sale what the form asks.
pub async fn sent(seat: &Seat<'_>, form: &FormCall, route: &Route<'_>) -> Result<(), Failed> {
    let done = put_on_sale(seat, form, route).await;
    StallScreen::mine().show_done(seat, done).await
}

async fn put_on_sale(
    seat: &Seat<'_>,
    form: &FormCall,
    route: &Route<'_>,
) -> Result<String, Stopped> {
    let wrong = || Refusal::of("mkt_invalid_number", &[]);
    let number = |field: &str| form.text(field).and_then(typed_number).ok_or_else(wrong);
    let price = number(PRICE)?;
    let hours = number(HOURS)?;
    let quantity = match form.text(QUANTITY) {
        Some(typed) => typed_number(typed).ok_or_else(wrong)?,
        None => 1,
    };
    let buyout = match form.text(BUYOUT).map(str::trim) {
        Some(typed) if !typed.is_empty() => Some(typed_number(typed).ok_or_else(wrong)?),
        _ => None,
    };
    let (item_id, copy_id) = match Piece::read(route.part(1), route.part(2)) {
        Some(Piece::Plain(item_id)) => (item_id, None),
        Some(Piece::Copy(copy_id)) => ("", Some(copy_id)),
        None => return Err(gone()),
    };
    // The price typed is for one; a listing is paid as a whole.
    let lot = Lot {
        item_id,
        copy_id,
        quantity,
        price: price.saturating_mul(quantity),
        kind: if route.part(0) == Some(AUCTION) {
            ListingType::Auction
        } else {
            ListingType::FixedPrice
        },
        buyout: buyout.map(|price| price.saturating_mul(quantity)),
        hours,
    };
    let price = put_up(seat, lot).await?;
    Ok(seat.said_number("mkt_sell_done", "price", price))
}
