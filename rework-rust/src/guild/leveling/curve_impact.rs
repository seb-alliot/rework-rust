//! `GET /leveling/curve-impact`: what a curve would change before it is
//! saved, without rewriting anything: how many members change level, how
//! many lose one, where they stand and which reward roles change hands
//! (`countCurveImpact` of the bot's `levelingService.ts`).
use std::collections::HashMap;

use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{LEVELING, curve::Curve, enter_to_read};
use crate::{
    cache,
    common::{response::Failure, sent_values::number},
    entities::{level_role_reward as reward, member_level},
    guild::{access::InGuild, network::data_server},
};

/// The levels the chart of the dashboard shows.
const WINDOW: i64 = 30;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    base_xp: Option<String>,
    linear_xp: Option<String>,
    exponent: Option<String>,
    max_level: Option<String>,
}

/// A setting of the address, read as JavaScript's `Number`: 0 when missing,
/// `None` for what isn't a number.
fn sent(text: Option<String>) -> Option<f64> {
    text.map_or(Some(0.0), |text| number(Some(&Value::String(text))))
}

/// The roles a member at `level` wears: every reward up to it when they stack,
/// else the highest one. `rewards` are sorted by level.
fn roles_at(rewards: &[(i32, String)], stacks: bool, level: i64) -> Vec<&str> {
    let mut earned = rewards
        .iter()
        .filter(|(asked, _)| i64::from(*asked) <= level)
        .map(|(_, role_id)| role_id.as_str());
    if stacks {
        earned.collect()
    } else {
        earned.next_back().into_iter().collect()
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, LEVELING).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let curve = Curve::normalised(
        sent(asked.base_xp),
        sent(asked.linear_xp),
        sent(asked.exponent),
        sent(asked.max_level),
    );
    // The same columns as the preview of the curve: the window follows the
    // ceiling, not the members.
    let columns = if curve.max_level > 0 {
        Ord::min(WINDOW, curve.max_level)
    } else {
        WINDOW
    };
    let mut distribution = vec![0_i64; usize::try_from(columns).unwrap_or(0)];
    let (mut total, mut changed, mut lowered, mut beyond) = (0_i64, 0_i64, 0_i64, 0_i64);

    let top: Option<i32> = member_level::Entity::find()
        .select_only()
        .column(member_level::Column::Xp)
        .filter(member_level::Column::GuildId.eq(data_id.as_str()))
        .order_by_desc(member_level::Column::Xp)
        .into_tuple()
        .one(db)
        .await?;
    let highest = top.map_or(0, |top| curve.level_of(i64::from(top)));
    // The roles belong to the server itself, even inside a network.
    let rewards: Vec<(i32, String)> = reward::Entity::find()
        .select_only()
        .columns([reward::Column::Level, reward::Column::RoleId])
        .filter(reward::Column::GuildId.eq(guild_id))
        .order_by_asc(reward::Column::Level)
        .into_tuple()
        .all(db)
        .await?;
    // Settings that can't be read count as roles that don't stack.
    let stacks = cache::leveling::stacks_rewards(db, guild_id)
        .await
        .unwrap_or(false);
    let mut gained: HashMap<&str, i64> = HashMap::new();
    let mut lost: HashMap<&str, i64> = HashMap::new();

    // One band of XP for each level: the levels written down inside it tell
    // who moves, without reading a single member.
    for level in 1..=highest {
        let mut band = member_level::Entity::find()
            .select_only()
            .column(member_level::Column::Level)
            .column_as(member_level::Column::UserId.count(), "members")
            .filter(member_level::Column::GuildId.eq(data_id.as_str()))
            .filter(member_level::Column::Xp.gte(curve.xp_for(level - 1)));
        // The last band stays open: at the ceiling, XP keeps growing.
        if level != highest {
            band = band.filter(member_level::Column::Xp.lt(curve.xp_for(level)));
        }
        let groups = band
            .group_by(member_level::Column::Level)
            .into_tuple::<(i32, i64)>()
            .all(db)
            .await?;

        let mut in_band = 0;
        for (written, members) in groups {
            let written = i64::from(written);
            in_band += members;
            if written == level {
                continue;
            }
            changed += members;
            if written > level {
                lowered += members;
            }
            if !rewards.is_empty() {
                let before = roles_at(&rewards, stacks, written);
                let after = roles_at(&rewards, stacks, level);
                for role in after.iter().filter(|role| !before.contains(role)) {
                    *gained.entry(*role).or_default() += members;
                }
                for role in before.iter().filter(|role| !after.contains(role)) {
                    *lost.entry(*role).or_default() += members;
                }
            }
        }
        total += in_band;
        match usize::try_from(level - 1)
            .ok()
            .and_then(|at| distribution.get_mut(at))
        {
            Some(column) => *column = in_band,
            None => beyond += in_band,
        }
    }

    // The busiest role first.
    let mut moved: Vec<&str> = gained.keys().copied().collect();
    for role in lost.keys() {
        if !gained.contains_key(role) {
            moved.push(*role);
        }
    }
    let count = |counts: &HashMap<&str, i64>, role: &str| counts.get(role).copied().unwrap_or(0);
    moved.sort_by_key(|role| std::cmp::Reverse(count(&gained, role) + count(&lost, role)));
    let reward_moves: Vec<Value> = moved
        .into_iter()
        .map(|role| json!({ "roleId": role, "gained": count(&gained, role), "lost": count(&lost, role) }))
        .collect();

    Ok(Json(json!({
        "total": total,
        "changed": changed,
        "lowered": lowered,
        "distribution": distribution,
        "beyond": beyond,
        "rewardMoves": reward_moves,
    }))
    .into_response())
}
