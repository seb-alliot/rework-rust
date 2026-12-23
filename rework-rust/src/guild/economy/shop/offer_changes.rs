//! `POST /api/shop-admin/{guild_id}/offers` and
//! `PATCH /api/shop-admin/{guild_id}/offers/{offer_id}`.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::ActiveValue::Unchanged;

use super::{MOST_OFFERS, enter, offers::OfferInPath, refused};
use crate::{
    common::{
        db::short_id,
        format::{is_discord_id, merged},
        request::JsonBody,
        response::Failure,
        sent_values::{cut, number, text},
        whole_row::whole_row,
    },
    discord::{bot_rights, server},
    entities::{
        rpg_item as item,
        shop_offer::{ActiveModel, Column, Entity, Model, ShopOfferKind},
    },
    guild::{access::Own, economy::reward_checks::items_of},
};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;
const LONGEST_NAME: usize = 80;
const LONGEST_DESCRIPTION: usize = 600;
const LONGEST_CATEGORY: usize = 40;
const LONGEST_ADDRESS: usize = 500;
const LONGEST_ITEM_ID: usize = 36;
const MOST_ROLES: usize = 10;

const PRICE: RangeInclusive<i32> = 0..=100_000_000;
const DAYS: RangeInclusive<i32> = 1..=365;
const COPIES: RangeInclusive<i32> = 1..=1_000;
const POINTS: RangeInclusive<i32> = 1..=1_000_000;
const STOCK: RangeInclusive<i32> = 0..=1_000_000;
const PER_MEMBER: RangeInclusive<i32> = 1..=1_000;
const LEVEL: RangeInclusive<i32> = 0..=1_000;

/// A whole number brought back within `limits`; `None` for what isn't a
/// number, an empty text for one.
fn whole(sent: Option<&Value>, limits: RangeInclusive<i32>) -> Option<i32> {
    let is_number = match sent? {
        Value::Number(_) => true,
        Value::String(text) => !text.trim().is_empty(),
        _ => false,
    };
    let number = number(sent).filter(|_| is_number)?;
    let (least, most) = (f64::from(*limits.start()), f64::from(*limits.end()));
    Some(number.floor().clamp(least, most) as i32)
}

/// Nothing sent, or an empty field of the form.
fn is_blank(sent: Option<&Value>) -> bool {
    sent.is_none_or(|sent| sent.is_null() || sent.as_str() == Some(""))
}

/// The picture of an offer: a secure address without any space.
fn picture(sent: Option<&Value>) -> Option<&str> {
    let address = text(sent);
    let rest = address
        .get(..8)
        .filter(|scheme| scheme.eq_ignore_ascii_case("https://"))
        .map(|_| &address[8..])?;
    let is_one = !rest.is_empty() && !rest.contains(char::is_whitespace);
    is_one.then(|| cut(address, LONGEST_ADDRESS))
}

/// The offer `sent` describes. It keeps only what its kind goes by: changing
/// the kind leaves no role on an offer of experience.
fn read(sent: &Value) -> Result<ActiveModel, Failure> {
    let field = |name: &str| sent.get(name);
    let wrong = |code: &str| refused(WRONG, code);

    let kind = match field("kind").and_then(Value::as_str) {
        Some("ROLE") => ShopOfferKind::Role,
        Some("ITEM") => ShopOfferKind::Item,
        Some("XP") => ShopOfferKind::Xp,
        Some("SUBSCRIPTION") => ShopOfferKind::Subscription,
        Some("CUSTOM") => ShopOfferKind::Custom,
        _ => return Err(wrong("invalid_kind")),
    };
    let is_role = kind == ShopOfferKind::Role;
    let is_item = kind == ShopOfferKind::Item;
    let is_subscription = kind == ShopOfferKind::Subscription;
    let is_custom = kind == ShopOfferKind::Custom;

    let name = cut(text(field("name")), LONGEST_NAME);
    if name.is_empty() {
        return Err(wrong("name_required"));
    }
    let Some(price) = whole(field("price"), PRICE) else {
        return Err(wrong("invalid_price"));
    };
    let role_id = field("roleId").and_then(Value::as_str);
    let role_id = role_id.filter(|id| (is_role || is_subscription) && is_discord_id(id));
    if (is_role || is_subscription) && role_id.is_none() {
        return Err(wrong("role_required"));
    }
    let item_id = field("itemId").and_then(Value::as_str);
    let item_id = item_id.filter(|id| is_item && (1..=LONGEST_ITEM_ID).contains(&id.len()));
    if is_item && item_id.is_none() {
        return Err(wrong("item_required"));
    }
    // A role may be given for good; a subscription always has a period.
    let has_days = is_subscription || (is_role && !is_blank(field("durationDays")));
    let days = whole(field("durationDays"), DAYS).filter(|_| has_days);
    if has_days && days.is_none() {
        return Err(wrong("invalid_duration"));
    }
    let quantity = match kind {
        ShopOfferKind::Item => whole(field("quantity"), COPIES),
        ShopOfferKind::Xp => whole(field("quantity"), POINTS),
        _ => Some(1),
    };
    let Some(quantity) = quantity else {
        return Err(wrong("invalid_quantity"));
    };

    let mut roles: Vec<String> = Vec::new();
    let asked = field("requiredRoleIds").and_then(Value::as_array);
    for id in asked.into_iter().flatten().filter_map(Value::as_str) {
        if is_discord_id(id) && roles.len() < MOST_ROLES && roles.iter().all(|kept| kept != id) {
            roles.push(id.to_string());
        }
    }
    let is_off = |name: &str| field(name) == Some(&Value::Bool(false));
    let category = cut(text(field("category")), LONGEST_CATEGORY);
    let description = cut(text(field("description")), LONGEST_DESCRIPTION);
    Ok(ActiveModel {
        kind: Set(kind),
        name: Set(name.to_string()),
        description: Set(description.to_string()),
        image_url: Set(picture(field("imageUrl")).map(str::to_string)),
        category: Set((!category.is_empty()).then(|| category.to_string())),
        price: Set(price),
        role_id: Set(role_id.map(str::to_string)),
        duration_days: Set(days),
        item_id: Set(item_id.map(str::to_string)),
        quantity: Set(quantity),
        stock: Set(whole(field("stock"), STOCK)),
        per_member_limit: Set(whole(field("perMemberLimit"), PER_MEMBER)),
        required_role_ids: Set(Some(roles)),
        min_level: Set(whole(field("minLevel"), LEVEL).unwrap_or(0)),
        // Done by hand: the staff always validates it.
        requires_approval: Set(is_custom || field("requiresApproval") == Some(&Value::Bool(true))),
        // A subscription is paid by whoever enjoys it.
        giftable: Set(!is_subscription && !is_off("giftable")),
        enabled: Set(!is_off("enabled")),
        ..Default::default()
    })
}

/// Refuses a role the bot can't give, and an item the server doesn't have.
async fn check(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    offer: &ActiveModel,
) -> Result<(), Failure> {
    if let Some(Some(role_id)) = offer.role_id.try_as_ref() {
        // Discord out of reach refuses nothing.
        let known = server::server(guild_id).await.ok();
        let known = known.as_deref().and_then(Option::as_ref);
        if let Some(known) = known {
            let role = known.roles.iter().find(|role| role.id == *role_id);
            let role = role.filter(|role| role.id != guild_id);
            let rights = bot_rights::on_server(guild_id).await;
            let can_give = role
                .zip(rights)
                .is_some_and(|(role, rights)| rights.is_over(role));
            if !can_give {
                return Err(refused(WRONG, "role_unmanageable"));
            }
        }
    }
    if let Some(Some(item_id)) = offer.item_id.try_as_ref() {
        let found = item::Entity::find_by_id(item_id.as_str())
            .filter(items_of(data_id))
            .count(db)
            .await?;
        if found == 0 {
            return Err(refused(WRONG, "item_missing"));
        }
    }
    Ok(())
}

/// `POST /offers`: the new offer goes last.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let offer = read(&body)?;
    check(db, &member.guild_id, &data_id, &offer).await?;
    let offers = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .count(db)
        .await?;
    if offers >= MOST_OFFERS as u64 {
        return Err(refused(StatusCode::CONFLICT, "too_many_offers"));
    }
    let offer = ActiveModel {
        // The buttons of the shop on Discord carry it.
        id: Set(short_id()),
        guild_id: Set(data_id),
        sort_order: Set(offers as i32),
        ..offer
    };
    let saved = offer.insert(db).await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": saved.id }))).into_response())
}

/// `PATCH /offers/{offer_id}`: what isn't sent stays as it was.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(OfferInPath { offer_id }): Path<OfferInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let before: Option<Model> = Entity::find_by_id(offer_id.as_str())
        .filter(Column::GuildId.eq(data_id.as_str()))
        .one(db)
        .await?;
    let Some(before) = before else {
        return Err(refused(StatusCode::NOT_FOUND, "offer_missing"));
    };
    let offer = read(&merged([whole_row(&before), body]))?;
    check(db, &member.guild_id, &data_id, &offer).await?;
    let offer = ActiveModel {
        id: Unchanged(offer_id),
        ..offer
    };
    offer.update(db).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
