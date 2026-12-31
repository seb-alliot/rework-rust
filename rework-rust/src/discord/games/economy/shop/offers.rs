//! The list of the offers, and the card of one.
use runique::prelude::*;

use super::{LONGEST_BUTTON, Outcome, back_button, data_id, heading, paragraphs};
use base_discord::{
    requests::messages::{
        Embed, Message,
        components::{Button, Component, Style},
        menus::{Asked as Question, Choice, Menu},
    },
    server_content::server::{self, Server},
};
use base_writing::{format::grouped_number, sent_values::cut_text};
use discord_game_screens::Seat;
use discord_shared::screens::panels::PRIMARY;
use entities_games::{
    rpg_item as item, rpg_profile as player,
    shop_offer::{self as offer, Model as Offer, ShopOfferKind},
    shop_order::{Model as Order, ShopOrderStatus},
    shop_settings,
};
use guild_economy::shop::{is_open, offers::on_sale, orders::told::Currency};
use guild_progression::players::Playing;

/// As many as a menu takes.
const MOST: usize = 25;
const LONGEST_CHOICE: usize = 100;
const LONGEST_TITLE: usize = 256;
const USUAL_PERIOD: i32 = 30;

pub fn is_waiting(order: &Order) -> bool {
    order.status == ShopOrderStatus::Pending
}

/// An offer of the server, on sale or not.
pub async fn named(seat: &Seat<'_>, offer_id: &str) -> Result<Option<Offer>, DbErr> {
    let data_id = data_id(seat).await;
    search!(offer::Entity => Id eq offer_id, GuildId eq data_id)
        .first(seat.db())
        .await
}

/// What the offers name besides themselves: the roles of the server, the items of the game.
struct Shelf {
    server: Arc<Option<Server>>,
    items: HashMap<String, item::Model>,
}

impl Shelf {
    async fn of(seat: &Seat<'_>, offers: &[Offer]) -> Result<Self, DbErr> {
        let ids: Vec<&str> = offers
            .iter()
            .filter(|offer| offer.kind == ShopOfferKind::Item)
            .filter_map(|offer| offer.item_id.as_deref())
            .collect();
        let items = if ids.is_empty() {
            Vec::new()
        } else {
            search!(item::Entity => Id in (ids)).all(seat.db()).await?
        };
        let server = server::server(seat.guild_id()).await;
        Ok(Self {
            server: server.unwrap_or_else(|error| {
                tracing::warn!(%error, guild_id = seat.guild_id(), "serveur de la boutique illisible");
                Arc::new(None)
            }),
            items: items.into_iter().map(|item| (item.id.clone(), item)).collect(),
        })
    }

    /// The name of the role, else its identifier.
    fn role<'a>(&'a self, offer: &'a Offer) -> &'a str {
        let role_id = offer.role_id.as_deref().unwrap_or_default();
        let mut roles = self.server.iter().flat_map(|server| &server.roles);
        let role = roles.find(|role| role.id == role_id);
        role.map_or(role_id, |role| role.name.as_str())
    }

    /// What the offer gives, in a line.
    fn summary(&self, seat: &Seat<'_>, offer: &Offer) -> String {
        let role = self.role(offer);
        match offer.kind {
            ShopOfferKind::Role => match offer.duration_days.filter(|days| *days != 0) {
                Some(days) => {
                    let days = days.to_string();
                    let values = [("role", role), ("days", days.as_str())];
                    seat.said_with("site_shop_kind_role_timed", &values)
                }
                None => seat.said_with("site_shop_kind_role", &[("role", role)]),
            },
            ShopOfferKind::Subscription => {
                let days = period(offer);
                let values = [("role", role), ("days", days.as_str())];
                seat.said_with("site_shop_kind_subscription", &values)
            }
            ShopOfferKind::Item => {
                let item = offer.item_id.as_ref().and_then(|id| self.items.get(id));
                let item = item.map_or_else(
                    || "?".to_string(),
                    |item| format!("{} {}", item.emoji, item.name).trim().to_string(),
                );
                let count = offer.quantity.to_string();
                let values = [("item", item.as_str()), ("count", count.as_str())];
                seat.said_with("site_shop_kind_item", &values)
            }
            ShopOfferKind::Xp => {
                let count = grouped_number(i64::from(offer.quantity), "fr");
                seat.said_with("site_shop_kind_xp", &[("count", &count)])
            }
            ShopOfferKind::Custom => seat.said("site_shop_kind_custom"),
        }
    }
}

fn period(offer: &Offer) -> String {
    offer.duration_days.unwrap_or(USUAL_PERIOD).to_string()
}

fn is_sold_out(offer: &Offer) -> bool {
    offer.stock.is_some_and(|stock| stock <= 0)
}

/// What the member has left, without giving them a character.
async fn balance_line(seat: &Seat<'_>) -> Result<String, DbErr> {
    let (data_id, user_id) = (seat.data_id(), seat.user_id());
    let player = search!(player::Entity => GuildId eq data_id, UserId eq user_id)
        .first(seat.db())
        .await?;
    let balance = player.map_or(0, |player| player.balance);
    let balance = seat.settings().amount(balance);
    Ok(seat.said_with("shop_cmd_balance", &[("balance", &balance)]))
}

/// All that is for sale, under `note` when there is something to say first.
pub async fn home(seat: &Seat<'_>, note: &str) -> Result<Message, DbErr> {
    let db = seat.db();
    let data_id = data_id(seat).await;
    let settings = shop_settings::Entity::find_by_id(data_id.as_str())
        .one(db)
        .await?;
    let mut offers = if is_open(settings.as_ref()) {
        on_sale(db, &data_id).await?
    } else {
        Vec::new()
    };
    offers.truncate(MOST);
    let shelf = Shelf::of(seat, &offers).await?;
    let server = (*shelf.server).as_ref();
    let server = server.map_or("", |server| server.name.as_str());
    let title = seat.said_with("shop_cmd_title", &[("guild", server)]);
    let embed = Embed {
        title,
        color: PRIMARY,
        ..Embed::default()
    };
    if offers.is_empty() {
        let why = if is_open(settings.as_ref()) {
            "site_shop_empty"
        } else {
            "site_shop_closed"
        };
        let embed = Embed {
            description: Some(seat.said(why)),
            ..embed
        };
        return Ok(Message::embed(embed).with_components(Vec::new()));
    }

    let lines = offers.iter().map(|offer| {
        let (name, price) = (&offer.name, seat.settings().amount(offer.price));
        let sold_out = if is_sold_out(offer) {
            format!(" · {}", seat.said("site_shop_rule_sold_out"))
        } else {
            String::new()
        };
        let summary = shelf.summary(seat, offer);
        format!("**{name}** · {price}{sold_out}\n{summary}")
    });
    let lines: Vec<String> = lines.collect();
    let embed = Embed {
        description: paragraphs(&[note, &lines.join("\n\n")]),
        footer: Some(balance_line(seat).await?),
        ..embed
    };
    let choices = offers.into_iter().map(|offer| {
        let description = cut_text(&offer.description, LONGEST_CHOICE).to_string();
        Choice {
            label: cut_text(&offer.name, LONGEST_CHOICE).to_string(),
            value: offer.id,
            description: Some(description).filter(|text| !text.is_empty()),
            ..Choice::default()
        }
    });
    let question = Question::one("shop:pick", seat.said("shop_cmd_pick"));
    let menu = Menu::of_choices(question, choices.collect());
    let mut rows = vec![Component::menu(menu)];
    let count = super::subscriptions::running(&data_id, seat.user_id())
        .count(db)
        .await?;
    if count > 0 {
        let label = seat.said_with("shop_cmd_mine", &[("count", &count.to_string())]);
        let mine = Button::new(Style::Secondary, "shop:mine", label);
        rows.push(Component::buttons(vec![mine]));
    }
    Ok(Message::embed(embed).with_components(rows))
}

/// An offer, its rules and what can be done with it.
pub async fn card(
    seat: &Seat<'_>,
    offer_id: &str,
    outcome: Option<&Outcome>,
) -> Result<Message, DbErr> {
    let offer = named(seat, offer_id).await?;
    let Some(offer) = offer.filter(|offer| offer.enabled) else {
        return home(seat, &seat.said("site_shop_err_unavailable")).await;
    };
    let shelf = Shelf::of(seat, std::slice::from_ref(&offer)).await?;
    let (color, told) = heading(outcome);
    let amount = seat.settings().amount(offer.price);
    let mut price = format!("**{amount}**");
    if offer.kind == ShopOfferKind::Subscription {
        let each = seat.said_with("site_shop_per_period", &[("days", &period(&offer))]);
        price.push_str(&format!(" ({each})"));
    }
    let embed = Embed {
        title: cut_text(&offer.name, LONGEST_TITLE).to_string(),
        description: paragraphs(&[
            &told,
            &shelf.summary(seat, &offer),
            &offer.description,
            &price,
            &rules(seat, &offer),
        ]),
        color,
        footer: Some(balance_line(seat).await?),
        thumbnail: offer.image_url.clone().filter(|url| !url.is_empty()),
        ..Embed::default()
    };
    Ok(Message::embed(embed).with_components(vec![buttons(seat, &offer, &amount)]))
}

fn rules(seat: &Seat<'_>, offer: &Offer) -> String {
    let counted = |text, name, count: i32| seat.said_with(text, &[(name, &count.to_string())]);
    let mut rules = Vec::new();
    if let Some(stock) = offer.stock {
        rules.push(if stock > 0 {
            counted("site_shop_rule_stock", "count", stock)
        } else {
            seat.said("site_shop_rule_sold_out")
        });
    }
    if let Some(most) = offer.per_member_limit {
        rules.push(counted("site_shop_rule_limit", "count", most));
    }
    let roles = offer.required_role_ids.iter().flatten();
    let roles: Vec<String> = roles.map(|id| format!("<@&{id}>")).collect();
    if !roles.is_empty() {
        let roles = roles.join(", ");
        rules.push(seat.said_with("site_shop_rule_roles", &[("roles", &roles)]));
    }
    if offer.min_level > 0 {
        rules.push(counted("site_shop_rule_level", "level", offer.min_level));
    }
    if offer.requires_approval {
        rules.push(seat.said("site_shop_rule_approval"));
    }
    let rules: Vec<String> = rules.iter().map(|rule| format!("• {rule}")).collect();
    rules.join("\n")
}

fn buttons(seat: &Seat<'_>, offer: &Offer, price: &str) -> Component {
    let (id, is_sold_out) = (&offer.id, is_sold_out(offer));
    let is_custom = offer.kind == ShopOfferKind::Custom;
    let action = if is_custom { "order" } else { "buy" };
    let label = seat.said_with("shop_cmd_buy", &[("price", price)]);
    let label = cut_text(&label, LONGEST_BUTTON);
    let mut buttons = vec![Button::new(
        Style::Success,
        format!("shop:{action}:{id}"),
        label,
    )];
    let mut offer_too = |action: &str, text: &str| {
        let name = format!("shop:{action}:{id}");
        buttons.push(Button::new(Style::Secondary, name, seat.said(text)));
    };
    if !is_custom {
        offer_too("order", "shop_cmd_code");
    }
    if offer.giftable {
        offer_too("gift", "shop_cmd_gift");
    }
    let buttons = buttons.into_iter();
    let mut buttons: Vec<Button> = buttons.map(|one| one.disabled(is_sold_out)).collect();
    buttons.push(back_button(seat));
    Component::buttons(buttons)
}
