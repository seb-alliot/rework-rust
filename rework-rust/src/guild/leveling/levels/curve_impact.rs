//! `GET /leveling/curve-impact`: what a curve would change before it is
//! saved, without rewriting anything: how many members change level, how
//! many lose one, where they stand and which reward roles change hands
//! (`countCurveImpact` of the bot's `levelingService.ts`).
use runique::prelude::*;

use super::bands::Bands;
use crate::{LEVELING, enter_to_read};
use base_database::level_settings;
use base_web::response::Failure;
use base_writing::sent_values::number_in;
use entities_progression::{level_role_reward as reward, member_level};
use guild_core::{access::InGuild, network::data_server_of};
use guild_progression::levels::Curve;

/// The levels the chart of the dashboard shows.
const WINDOW: i64 = 30;

/// The name of the level a curve gives, in the query that counts them.
const LEVEL_AFTER: &str = "level_after";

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
fn sent_number(text: Option<String>) -> Option<f64> {
    text.map_or(Some(0.0), |text| number_in(&text))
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

/// How many members go from one level to another: the level the bands give them,
/// the one written down, and their number. One query for every level.
async fn levels_after(
    db: &ADb,
    data_id: &str,
    bands: Option<Bands>,
) -> Result<Vec<(i32, i32, i64)>, DbErr> {
    let Some(bands) = bands else {
        return Ok(Vec::new());
    };
    member_level::Entity::find()
        .select_only()
        .expr_as(bands.level(), LEVEL_AFTER)
        .column(member_level::Column::Level)
        .column_as(member_level::Column::UserId.count(), "members")
        .filter(bands.members(data_id))
        .group_by(Expr::col(LEVEL_AFTER))
        .group_by(member_level::Column::Level)
        .into_tuple()
        .all(db)
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurveImpactAnswer<'a> {
    pub total: i64,
    pub changed: i64,
    pub lowered: i64,
    pub distribution: Vec<i64>,
    pub beyond: i64,
    pub reward_moves: Vec<ListedRewardMove<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedRewardMove<'a> {
    pub role_id: &'a str,
    pub gained: i64,
    pub lost: i64,
}

/// The members who gain and lose each role, by role.
#[derive(Default)]
struct RoleMoves<'a> {
    gained: HashMap<&'a str, i64>,
    lost: HashMap<&'a str, i64>,
}

impl<'a> RoleMoves<'a> {
    /// `members` more go from the roles `before` to the roles `after`.
    fn count(&mut self, members: i64, before: &[&'a str], after: &[&'a str]) {
        for role in after.iter().filter(|role| !before.contains(role)) {
            *self.gained.entry(role).or_default() += members;
        }
        for role in before.iter().filter(|role| !after.contains(role)) {
            *self.lost.entry(role).or_default() += members;
        }
    }

    /// The busiest role first.
    fn listed(mut self) -> Vec<ListedRewardMove<'a>> {
        let mut moves: Vec<_> = self
            .gained
            .into_iter()
            .map(|(role_id, gained)| ListedRewardMove {
                role_id,
                gained,
                lost: self.lost.remove(role_id).unwrap_or(0),
            })
            .collect();
        moves.extend(
            self.lost
                .into_iter()
                .map(|(role_id, lost)| ListedRewardMove {
                    role_id,
                    gained: 0,
                    lost,
                }),
        );
        moves.sort_by_key(|moved| std::cmp::Reverse(moved.gained + moved.lost));
        moves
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
    let data_id = data_server_of(db, guild_id, member_level::Entity).await;
    let curve = Curve::normalised(
        sent_number(asked.base_xp),
        sent_number(asked.linear_xp),
        sent_number(asked.exponent),
        sent_number(asked.max_level),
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

    // The roles belong to the server itself, even inside a network.
    let rewards = search!(reward::Entity => GuildId eq guild_id, asc Level)
        .into_select()
        .select_only()
        .columns([reward::Column::Level, reward::Column::RoleId])
        .into_tuple::<(i32, String)>()
        .all(db);
    let (bands, rewards, stacks) = tokio::join!(
        Bands::read(db, &data_id, &curve),
        rewards,
        level_settings::stacks_rewards(db, guild_id)
    );
    let (bands, rewards) = (bands?, rewards?);
    // Settings that can't be read count as roles that don't stack.
    let stacks = stacks.unwrap_or(false);
    let mut moves = RoleMoves::default();

    // One band of XP for each level: the levels written down inside it tell
    // who moves, without reading a single member.
    for (level, written, members) in levels_after(db, &data_id, bands).await? {
        let (level, written) = (i64::from(level), i64::from(written));
        total += members;
        match usize::try_from(level - 1)
            .ok()
            .and_then(|at| distribution.get_mut(at))
        {
            Some(column) => *column += members,
            None => beyond += members,
        }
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
            moves.count(members, &before, &after);
        }
    }

    Ok(Json(CurveImpactAnswer {
        total,
        changed,
        lowered,
        distribution,
        beyond,
        reward_moves: moves.listed(),
    })
    .into_response())
}
