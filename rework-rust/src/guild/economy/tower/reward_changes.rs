//! `POST /economy/tower/rewards` and `DELETE
//! /economy/tower/rewards/{reward_id}`: what the Tower sells for shards, and
//! what it gives at a floor.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::ActiveValue::Unchanged;

use super::MOST_REWARDS;
use crate::{
    common::{
        request::JsonBody,
        response::Failure,
        sent_values::{clamped, length, text},
        whole_row::whole_row,
    },
    entities::rpg_tower_reward::{ActiveModel, Column, Entity, Model},
    guild::{
        access::InGuild,
        economy::{
            enter, refused,
            reward_checks::{check_items, check_role, check_titles},
            written,
        },
        network::data_server,
    },
};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;
const LONGEST_NAME: usize = 50;
const LONGEST_DESCRIPTION: usize = 300;
const SOLD: &str = "SHOP";
const GIVEN: &str = "MILESTONE";
/// What a reward may raise: points to spend, a statistic, or one at random.
const STATISTICS: [&str; 6] = ["POINTS", "ATTACK", "DEFENSE", "SPEED", "HEALTH", "RANDOM"];
/// When a limit of purchases starts over.
const PERIODS: [&str; 3] = ["NEVER", "DAILY", "WEEKLY"];

const PRICE: RangeInclusive<i32> = 1..=1_000_000;
const FLOOR: RangeInclusive<i32> = 1..=1_000;
const AMOUNT: RangeInclusive<i32> = 0..=1_000_000;
const POINTS: RangeInclusive<i32> = 1..=100;
const ENERGY: RangeInclusive<i32> = 0..=2_000_000;
const VOUCHERS: RangeInclusive<i32> = 0..=10;
const PURCHASES: RangeInclusive<i32> = 0..=10_000;

#[derive(Deserialize)]
pub struct RewardInPath {
    reward_id: String,
}

/// What `body` says of a reward, once it holds together.
fn read(body: &Value) -> Result<ActiveModel, Failure> {
    let field = |name: &str| body.get(name);
    let kind = field("kind").and_then(Value::as_str);
    let Some(kind) = [SOLD, GIVEN].into_iter().find(|known| Some(*known) == kind) else {
        return Err(refused(WRONG, "api.tower_reward_kind_invalid"));
    };
    let is_sold = kind == SOLD;
    let name = text(field("name"));
    if name.is_empty() {
        return Err(refused(WRONG, "api.tower_reward_unnamed"));
    }
    if length(name) > LONGEST_NAME {
        let why = tf("api.tower_name_too_long", &[LONGEST_NAME]);
        return Err(Failure::refused(WRONG, &why));
    }
    let description = text(field("description"));
    if length(description) > LONGEST_DESCRIPTION {
        let why = tf("api.tower_description_too_long", &[LONGEST_DESCRIPTION]);
        return Err(Failure::refused(WRONG, &why));
    }
    let written = text(field("stat"));
    let stat = STATISTICS.into_iter().find(|stat| *stat == written);
    if stat.is_none() && !written.is_empty() {
        return Err(refused(WRONG, "api.tower_reward_stat_invalid"));
    }

    let filled = |name: &str| {
        let value = text(field(name));
        (!value.is_empty()).then(|| value.to_string())
    };
    let number = |name: &str, limits, usual| clamped(field(name), limits, usual);
    let (title_id, role_id, item_name) = (filled("titleId"), filled("roleId"), filled("itemName"));
    let coins = number("coins", AMOUNT, 0);
    let xp = number("xp", AMOUNT, 0);
    let clan_points = number("clanPoints", AMOUNT, 0);
    let shards = if is_sold {
        0
    } else {
        number("shards", AMOUNT, 0)
    };
    let max_energy = number("maxEnergy", ENERGY, 0);
    let vouchers = number("reclassVouchers", VOUCHERS, 0);
    let is_nothing = title_id.is_none()
        && role_id.is_none()
        && item_name.is_none()
        && stat.is_none()
        && [coins, xp, clan_points, shards, max_energy, vouchers] == [0; 6];
    if is_nothing {
        return Err(refused(WRONG, "api.tower_reward_empty"));
    }
    // A floor gives once, whatever is sent.
    let is_repeated = is_sold && field("repeatable") == Some(&Value::Bool(true));
    if is_repeated && (title_id.is_some() || role_id.is_some()) {
        // Owned once: buying it again would be paying for nothing.
        return Err(refused(WRONG, "api.tower_reward_not_repeatable"));
    }
    let most = if is_repeated {
        number("maxPurchases", PURCHASES, 0)
    } else {
        0
    };
    let period = field("limitPeriod").and_then(Value::as_str);
    let period = PERIODS
        .into_iter()
        .find(|known| most > 0 && Some(*known) == period);

    Ok(ActiveModel {
        kind: Set(kind.to_string()),
        name: Set(name.to_string()),
        description: Set(description.to_string()),
        emoji: Set(text(field("emoji")).to_string()),
        price: Set(if is_sold {
            number("price", PRICE, 100)
        } else {
            0
        }),
        floor: Set(if is_sold {
            0
        } else {
            number("floor", FLOOR, 10)
        }),
        repeatable: Set(is_repeated),
        title_id: Set(title_id),
        role_id: Set(role_id),
        coins: Set(coins),
        xp: Set(xp),
        clan_points: Set(clan_points),
        item_name: Set(item_name),
        shards: Set(shards),
        stat: Set(stat.map(str::to_string)),
        stat_amount: Set(stat.map_or(0, |_| number("statAmount", POINTS, 1))),
        max_energy: Set(max_energy),
        reclass_vouchers: Set(vouchers),
        max_purchases: Set(most),
        limit_period: Set(period.unwrap_or(PERIODS[0]).to_string()),
        enabled: Set(field("enabled") != Some(&Value::Bool(false))),
        ..Default::default()
    })
}

async fn find(db: &ADb, data_id: &str, reward_id: &str) -> Result<Model, Failure> {
    let reward = Entity::find_by_id(reward_id)
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await?;
    reward.ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.tower_reward_not_found"))
}

/// `POST /economy/tower/rewards`: adds a reward, or writes the one whose `id`
/// is sent.
pub async fn write(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(refused(WRONG, "api.body_missing"));
    }
    let columns = read(&body)?;
    let data_id = data_server(db, &member.guild_id).await;
    let named = |name: &str| -> Vec<&str> {
        let named = Some(text(body.get(name))).filter(|named| !named.is_empty());
        named.into_iter().collect()
    };
    check_titles(db, &data_id, &named("titleId")).await?;
    for role_id in named("roleId") {
        check_role(db, &member, role_id).await?;
    }
    check_items(db, &member, &data_id, &named("itemName")).await?;

    let id = body.get("id").and_then(Value::as_str);
    let (reward, action) = if let Some(id) = id.filter(|id| !id.is_empty()) {
        find(db, &data_id, id).await?;
        let row = ActiveModel {
            id: Unchanged(id.to_string()),
            ..columns
        };
        (row.update(db).await?, "Modification récompense de Tour")
    } else {
        let count = Entity::find()
            .filter(Column::GuildId.eq(data_id.as_str()))
            .count(db)
            .await?;
        if count >= u64::from(MOST_REWARDS) {
            let why = tf("api.tower_too_many_rewards", &[MOST_REWARDS]);
            return Err(Failure::refused(WRONG, &why));
        }
        let row = ActiveModel {
            guild_id: Set(data_id),
            ..columns
        };
        (row.insert(db).await?, "Création récompense de Tour")
    };
    written(&engine, &member, "Manuel", action, &reward.name).await;
    Ok(Json(json!({ "reward": whole_row(&reward) })).into_response())
}

/// `DELETE /economy/tower/rewards/{reward_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(RewardInPath { reward_id }): Path<RewardInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let reward = find(db, &data_id, &reward_id).await?;
    Entity::delete_by_id(reward_id).exec(db).await?;

    let action = "Suppression récompense de Tour";
    written(&engine, &member, "Manuel", action, &reward.name).await;
    Ok(Json(json!({ "success": true })).into_response())
}
