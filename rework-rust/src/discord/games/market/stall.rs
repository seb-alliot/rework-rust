//! The stall: the listings of a tab, five at a time, each with the button that leads to it.
use super::{
    Market,
    texts::{MarketTexts, enchantments, lines, piece_name, purse, relative, seller_names},
};
use base_discord::requests::messages::{
    components::{Accessory, Button, Component, Style, Text},
    menus::{Asked as AskedChoice, Choice, Menu},
};
use discord_game_screens::{
    GameIcons, GameText, Panel, Route, Rpg, Screen, Seat, View, icons::colors,
};
use discord_rpg::bag_screens::{
    bag::{ALL, BagScreen, CATEGORIES},
    item_texts::ItemTexts,
};
use entities_games::rpg_item::Model as Item;
use entities_settings::marketplace_listing::{ListingType, Model as Listing};
use guild_adventures::auction_house::stall::{Asked, last_sales};
use guild_progression::{players::Playing, refusals::Stopped};
use guild_rpg::characters::enchantments::cleaned;

const ON_A_PAGE: u64 = 5;
const SALES_SHOWN: u64 = 5;
const LONGEST_LINE: usize = 500;
const LONGEST_CHOICE: usize = 100;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Shop,
    Auction,
    Mine,
}

impl Tab {
    const fn key(self) -> &'static str {
        match self {
            Self::Shop => "shop",
            Self::Auction => "auction",
            Self::Mine => "mine",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Shop => "mkt_tab_shop",
            Self::Auction => "mkt_tab_auction",
            Self::Mine => "mkt_tab_mine",
        }
    }
}

/// A place in the market, which every button carries to come back to it.
#[derive(Clone, Copy)]
pub struct StallScreen {
    tab: Tab,
    category: &'static str,
    page: i32,
}

/// The first page of the shop.
impl Default for StallScreen {
    fn default() -> Self {
        Self::at(None, None, 0)
    }
}

impl StallScreen {
    pub fn at(tab: Option<&str>, category: Option<&str>, page: i32) -> Self {
        let tab = match tab {
            Some("auction") => Tab::Auction,
            Some("mine") => Tab::Mine,
            _ => Tab::Shop,
        };
        let known = CATEGORIES
            .into_iter()
            .find(|known| Some(*known) == category);
        Self {
            tab,
            category: known.unwrap_or(ALL),
            page: Ord::max(0, page),
        }
    }

    /// The place a button carries from its part `first` on.
    pub fn carried_by(route: &Route<'_>, first: usize) -> Self {
        Self::at(
            route.part(first),
            route.part(first + 1),
            route.number(first + 2),
        )
    }

    pub fn mine() -> Self {
        Self::at(Some(Tab::Mine.key()), None, 0)
    }

    /// A button that carries `about` and this place.
    pub fn id_for(self, seat: &Seat<'_>, action: &str, about: Option<&str>) -> String {
        let page = self.page.to_string();
        let mut rest = Vec::with_capacity(4);
        rest.extend(about);
        rest.extend([self.tab.key(), self.category, &page]);
        Market::id(seat, action, &rest)
    }

    pub fn id(self, seat: &Seat<'_>) -> String {
        self.id_for(seat, "view", None)
    }

    pub fn back_button(self, seat: &Seat<'_>) -> Button {
        Button::new(Style::Secondary, self.id(seat), seat.said("mkt_btn_back"))
            .with_emoji(&seat.emojis.icon("rpgBack"))
    }

    fn line(
        self,
        seat: &Seat<'_>,
        (listing, item): &(Listing, Option<Item>),
        seller: &str,
    ) -> Component {
        let name = piece_name(item.as_ref(), listing.upgrade);
        let about = item.as_ref();
        let kind = about.map_or_else(String::new, |item| seat.rarity_and_kind(item));
        let seller = seat.said_with("mkt_listing_seller", &[("seller", seller)]);
        let when = relative(listing.expires_at);
        let expires = seat.said_with("mkt_listing_expires", &[("when", &when)]);
        let written = lines(vec![
            format!("{name} ×{}", listing.quantity),
            enchantments(&cleaned(&listing.enchants)),
            about.map_or_else(String::new, |item| seat.numbers_of(item)),
            seat.price_of(listing),
            format!("-# {kind} · {seller} · {expires}"),
        ]);
        let (action, style, label) = if listing.seller_id == seat.user_id() {
            ("cancel", Style::Danger, "mkt_btn_withdraw")
        } else if listing.kind == ListingType::Auction {
            ("open", Style::Primary, "mkt_btn_bid")
        } else {
            ("open", Style::Success, "mkt_btn_buy")
        };
        let id = self.id_for(seat, action, Some(&listing.id));
        Component::section(
            vec![Text::new(written.shortened(LONGEST_LINE))],
            Accessory::Button(Button::new(style, id, seat.said(label))),
        )
    }

    fn tabs_row(self, seat: &Seat<'_>) -> Component {
        let tab = |tab: Tab, emoji: &str| {
            let style = if tab == self.tab {
                Style::Primary
            } else {
                Style::Secondary
            };
            let to = Self {
                tab,
                page: 0,
                ..self
            };
            Button::new(style, to.id(seat), seat.said(tab.label())).with_emoji(emoji)
        };
        let looks = ("rpgSell", "mkt_btn_sell");
        Component::buttons(vec![
            tab(Tab::Shop, &seat.emojis.icon("rpgShop")),
            tab(Tab::Auction, "🔨"),
            tab(Tab::Mine, &seat.emojis.icon("rpgBag")),
            Market::button(seat, Style::Success, looks, "sellpick", &["0"]),
        ])
    }

    fn categories_row(self, seat: &Seat<'_>) -> Component {
        let choices = CATEGORIES.into_iter().map(|category| Choice {
            label: BagScreen::category_label(seat, category).shortened(LONGEST_CHOICE),
            value: category.to_string(),
            is_chosen: category == self.category,
            ..Choice::default()
        });
        let asked = AskedChoice::one(
            Market::id(seat, "cat", &[self.tab.key()]),
            seat.said("rpg_inventory_category_placeholder"),
        );
        Component::menu(Menu::of_choices(asked, choices.collect()))
    }

    /// The names end with a letter: Discord refuses two buttons of the same name, and the
    /// first page is also where the tab leads.
    fn turning_row(self, seat: &Seat<'_>, page_count: i32) -> Component {
        let mut buttons = Market::page_buttons(seat, self.page, page_count, |page| {
            format!("{}:p", Self { page, ..self }.id(seat))
        });
        let refresh = format!("{}:r", self.id(seat));
        let refresh = Button::new(Style::Secondary, refresh, seat.said("mkt_btn_refresh"));
        buttons.push(refresh.with_emoji(&seat.emojis.icon("rpgRefresh")));
        // Opened from `/rpg`, the market takes its place in the same message.
        if seat.settings().rpg_enabled {
            buttons.push(Rpg::home_button(seat));
        }
        Component::buttons(buttons)
    }

    async fn sales(self, seat: &Seat<'_>) -> Result<Option<String>, Stopped> {
        let sales = last_sales(seat.db(), seat.data_id(), seat.user_id(), SALES_SHOWN).await?;
        if sales.is_empty() {
            return Ok(None);
        }
        let emoji = &seat.settings().currency_emoji;
        let mut written = vec![format!("### {}", seat.said("mkt_recent_sales"))];
        written.extend(sales.iter().map(|(sale, item)| {
            let name = piece_name(item.as_ref(), sale.upgrade);
            let when = relative(sale.created_at);
            format!(
                "{name} ×{} · **{}** {emoji} · {when}",
                sale.quantity, sale.price
            )
        }));
        Ok(Some(written.join("\n")))
    }
}

impl Screen for StallScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let is_mine = self.tab == Tab::Mine;
        let asked = Asked {
            kind: match self.tab {
                Tab::Shop => Some(ListingType::FixedPrice),
                Tab::Auction => Some(ListingType::Auction),
                Tab::Mine => None,
            },
            item_kind: Some(self.category).filter(|category| *category != ALL),
            seller_id: is_mine.then(|| seat.user_id()),
        };
        let page = u64::try_from(self.page).unwrap_or(0);
        let stall = asked.page(seat.db(), seat.data_id(), page, ON_A_PAGE);
        let (stall, purse) = runique::tokio::try_join!(stall, purse(seat))?;
        let as_shown = |number: u64| i32::try_from(number).unwrap_or(i32::MAX);
        let here = Self {
            page: as_shown(stall.page),
            ..*self
        };
        let sellers = stall
            .listings
            .iter()
            .map(|(listing, _)| listing.seller_id.as_str());
        let names = seller_names(seat, sellers.collect()).await;

        let icon = seat.emojis.icon("rpgShop");
        let title = seat.said("mkt_title");
        let balance = purse.map_or(0, |(balance, _)| balance);
        let summary = seat.said_coins("mkt_summary", "balance", balance);
        let tab = seat.said(self.tab.label());
        let category = BagScreen::category_label(seat, self.category);
        let mut parts = vec![
            Component::text(format!("## {icon} {title}\n{summary}")),
            Component::separator(true),
            Component::text(format!("### {tab} · {category} ({})", stall.total)),
        ];
        if stall.listings.is_empty() {
            let empty = if is_mine {
                "mkt_empty_mine"
            } else {
                "mkt_empty"
            };
            parts.push(Component::text(format!("*{}*", seat.said(empty))));
        }
        parts.extend(stall.listings.iter().map(|line| {
            let seller = names.get(&line.0.seller_id).unwrap_or(&line.0.seller_id);
            here.line(seat, line, seller)
        }));
        if is_mine && let Some(sales) = self.sales(seat).await? {
            parts.push(Component::separator(true));
            parts.push(Component::text(sales));
        }

        let mut rows = vec![
            here.tabs_row(seat),
            here.categories_row(seat),
            here.turning_row(seat, as_shown(stall.page_count)),
        ];
        // Turned off for the whole server, the private messages aren't chosen here.
        if let Some((_, takes_news)) = purse
            && is_mine
            && seat.settings().market_dm_enabled
        {
            let (choice, label) = if takes_news {
                ("off", "mkt_btn_dm_off")
            } else {
                ("on", "mkt_btn_dm_on")
            };
            let id = here.id_for(seat, "dm", Some(choice));
            let button = Button::new(Style::Secondary, id, seat.said(label));
            rows.push(Component::buttons(vec![button]));
        }
        Ok(View::of_parts(colors::TRADE, parts).with_rows(rows))
    }
}
