//! `GET /api/shop-admin/{guild_id}`: everything the page of the shop shows:
//! its settings, offers and codes, the orders, and what an offer can be made
//! of on the server.
mod answers;

pub use answers::{ListedChannel, ListedRole, ListedShopItem, OverviewAnswer, OverviewCurrency};
use std::cmp::Reverse;

use chrono::TimeDelta;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{Condition, Select};
use sea_query::Func;

use super::{enter, settings};
use base::{
    common::{
        database::{db::now, whole_row::whole_row},
        web::response::Failure,
    },
    discord::{
        people::identities::{Identity, of_members, once_each},
        rights::{
            bot_rights::{self, BotRights},
            permissions::SEND_MESSAGES,
        },
        server_content::server::{self, Channel, Role, Server, kind},
    },
};
use entities_games::{
    economy_config, rpg_item as item, shop_offer as offer, shop_order as order,
    shop_order::ShopOrderStatus, shop_promo_code as code, shop_settings,
};
use guild_core::access::Own;

const SALES_DAYS: i64 = 30;
const MOST_PENDING: u64 = 100;
const MOST_RECENT: u64 = 50;
const MOST_ITEMS: u64 = 500;
const PICTURE: u16 = 256;
const USUAL_CURRENCY: &str = "KotboCoins";

/// The settings of a shop nobody has set up yet.
fn usual_settings(data_id: &str) -> Value {
    json!({
        "guildId": data_id,
        "enabled": true,
        "approvalChannelId": null,
        "logChannelId": null,
        "graceDays": 3,
        "webShopEnabled": false,
        "webShopTitle": null,
        "webShopDescription": null,
        "webShopAccentColor": null,
        "webShopBannerUrl": null,
        "webShopCustomCss": null,
    })
}

/// How many times each offer was sold lately, and what it brought.
async fn sales(db: &ADb, data_id: &str) -> Result<HashMap<String, (i64, i64)>, DbErr> {
    let price = Expr::col(order::Column::Price);
    let rows: Vec<(Option<String>, i64, Option<i64>)> = order::Entity::find()
        .select_only()
        .column(order::Column::OfferId)
        .column_as(order::Column::Id.count(), "sold")
        .expr_as(Func::sum(price), "revenue")
        .filter(order::Column::GuildId.eq(data_id))
        .filter(order::Column::Status.eq(ShopOrderStatus::Completed))
        .filter(order::Column::CreatedAt.gte(now() - TimeDelta::days(SALES_DAYS)))
        .group_by(order::Column::OfferId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(offer_id, sold, revenue)| Some((offer_id?, (sold, revenue.unwrap_or(0)))))
        .collect())
}

/// The latest orders of the server.
fn orders(data_id: &str) -> Select<order::Entity> {
    order::Entity::find()
        .filter(order::Column::GuildId.eq(data_id))
        .order_by_desc(order::Column::CreatedAt)
}

/// The items an offer can give: the server's own, and those the game ships
/// with.
async fn items(db: &ADb, data_id: &str) -> Result<Vec<ListedShopItem>, DbErr> {
    let of_server = Condition::any()
        .add(item::Column::GuildId.eq(data_id))
        .add(item::Column::GuildId.is_null());
    let items: Vec<(String, String, String, String)> = item::Entity::find()
        .select_only()
        .columns([
            item::Column::Id,
            item::Column::Name,
            item::Column::Emoji,
            item::Column::Kind,
        ])
        .filter(of_server)
        .order_by_asc(item::Column::Name)
        .limit(MOST_ITEMS)
        .into_tuple()
        .all(db)
        .await?;
    Ok(items
        .into_iter()
        .map(|(id, name, emoji, kind)| ListedShopItem {
            id,
            name,
            emoji,
            kind,
        })
        .collect())
}

fn shown_order(order: &order::Model, people: &HashMap<String, Identity>) -> Value {
    let name_of = |id: &String| {
        people
            .get(id)
            .map_or_else(|| id.clone(), |who| who.name.clone())
    };
    let mut shown = whole_row(order);
    shown["buyerName"] = json!(name_of(&order.buyer_id));
    shown["recipientName"] = json!(name_of(&order.recipient_id));
    shown
}

/// The text channels the bot can write in, in the order of the server.
fn channels<'a>(server: &'a Server, rights: &'a BotRights) -> Vec<ListedChannel<'a>> {
    let mut channels: Vec<&Channel> = server
        .channels
        .iter()
        .filter(|channel| matches!(channel.kind, kind::TEXT | kind::ANNOUNCEMENT))
        .filter(|channel| {
            let needed = [("SendMessages", SEND_MESSAGES)];
            rights.lacks_in(server, &channel.id, &needed).is_empty()
        })
        .collect();
    channels.sort_by_key(|channel| channel.position);
    channels
        .iter()
        .map(|channel| ListedChannel {
            id: &channel.id,
            name: &channel.name,
        })
        .collect()
}

/// The roles an offer can give, the highest first, and whether the bot can
/// give each.
fn roles<'a>(server: &'a Server, rights: &'a BotRights) -> Vec<ListedRole<'a>> {
    let mut roles: Vec<&Role> = server
        .roles
        .iter()
        .filter(|role| !server.is_everyone(role) && !role.managed)
        .collect();
    roles.sort_by_key(|role| Reverse(role.position));
    roles
        .iter()
        .map(|role| ListedRole {
            id: &role.id,
            name: &role.name,
            color: format!("#{:06x}", role.color),
            assignable: rights.is_over(role),
        })
        .collect()
}

/// `GET /api/shop-admin/{guild_id}`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let data_id = data_id.as_str();
    let guild_id = member.guild_id.as_str();

    let set = shop_settings::Entity::find_by_id(data_id).one(db);
    let offers = offer::Entity::find()
        .filter(offer::Column::GuildId.eq(data_id))
        .order_by_asc(offer::Column::SortOrder)
        .order_by_asc(offer::Column::CreatedAt)
        .all(db);
    let codes = code::Entity::find()
        .filter(code::Column::GuildId.eq(data_id))
        .order_by_desc(code::Column::CreatedAt)
        .all(db);
    let pending = orders(data_id)
        .filter(order::Column::Status.eq(ShopOrderStatus::Pending))
        .limit(MOST_PENDING)
        .all(db);
    let recent = orders(data_id).limit(MOST_RECENT).all(db);
    let currency = economy_config::Entity::find_by_id(data_id)
        .select_only()
        .columns([
            economy_config::Column::CurrencyName,
            economy_config::Column::CurrencyEmoji,
        ])
        .into_tuple::<(String, String)>()
        .one(db);
    let read = async {
        tokio::try_join!(
            set,
            offers,
            codes,
            pending,
            recent,
            currency,
            sales(db, data_id),
            items(db, data_id),
        )
    };
    let on_discord =
        async { tokio::join!(server::server(guild_id), bot_rights::on_server(guild_id)) };
    let (read, (server, rights)) = tokio::join!(read, on_discord);
    let (set, offers, codes, pending, recent, currency, sales, items) = read?;

    let buyers = pending
        .iter()
        .chain(&recent)
        .flat_map(|order| [order.buyer_id.as_str(), order.recipient_id.as_str()]);
    let people = of_members(db, guild_id, &once_each(buyers), PICTURE).await?;

    // Without Discord the page keeps everything but its two lists of choices.
    let server = server.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let (channels, roles) = match (server, &rights) {
        (Some(server), Some(rights)) => (channels(server, rights), roles(server, rights)),
        _ => (Vec::new(), Vec::new()),
    };
    let (currency_name, currency_emoji) =
        currency.unwrap_or_else(|| (USUAL_CURRENCY.to_string(), String::new()));
    let offers: Vec<Value> = offers
        .iter()
        .map(|offer| {
            let (count, revenue) = sales.get(&offer.id).copied().unwrap_or_default();
            let mut shown = whole_row(offer);
            shown["sales30d"] = json!({ "count": count, "revenue": revenue });
            shown
        })
        .collect();
    let with_names = |orders: &[order::Model]| -> Vec<Value> {
        orders
            .iter()
            .map(|order| shown_order(order, &people))
            .collect()
    };

    Ok(Json(OverviewAnswer {
        settings: set
            .as_ref()
            .map_or_else(|| usual_settings(data_id), settings::settings_as_json),
        channels,
        currency: OverviewCurrency {
            name: currency_name,
            emoji: currency_emoji,
        },
        offers,
        codes: codes.iter().map(whole_row).collect::<Vec<_>>(),
        pending: with_names(&pending),
        recent: with_names(&recent),
        items,
        roles,
    })
    .into_response())
}
