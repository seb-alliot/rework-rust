//! What a team earns for its raid, shared between those who struck (`rewardTeam`).
use std::collections::BTreeSet;

use runique::{
    prelude::*,
    sea_orm::{DatabaseTransaction, TransactionTrait},
};

use super::teams::Reserve;
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use entities_games::{
    rpg_raid::Model as Raid,
    rpg_raid_assault as assault,
    rpg_raid_team::{Column, Entity, Model as Team},
};
use guild_progression::{
    characters,
    clans::{contributions::source, member_points::Award},
    game_rules, game_settings,
    quests::teams::PaidTogether,
};
use guild_rpg::{chance::js_numbers::rounded, raids::stakes::shared_out};

/// What a member of the team really received.
#[derive(Clone, Debug)]
pub struct Share {
    pub user_id: String,
    pub xp: i64,
    pub coins: i64,
    /// For their clan, or as experience for their guild of the game.
    pub points: i64,
}

pub trait Rewarding {
    /// Pays a team, once: everything when its boss fell, the consolation otherwise. Empty for
    /// a team already paid, or that never struck.
    fn reward(
        &self,
        engine: &AEngine,
        team_id: &str,
    ) -> impl Future<Output = Result<Vec<Share>, DbErr>> + Send;
}

impl Rewarding for Raid {
    async fn reward(&self, engine: &AEngine, team_id: &str) -> Result<Vec<Share>, DbErr> {
        let Some((team, mut shares)) = pay(&engine.db, self, team_id).await? else {
            return Ok(Vec::new());
        };
        let victory = team.remaining_health <= 0;
        for share in shares.iter().filter(|share| share.is_paid()) {
            let rewarded = BusinessEvent::RpgRaidRewarded {
                user_id: share.user_id.clone(),
                boss_name: self.boss_name.clone(),
                victory,
                xp: share.xp,
                coins: share.coins,
            };
            announce(&self.guild_id, &rewarded);
        }
        let points = TeamPoints {
            raid: self,
            team: &team,
            shares: &shares,
        };
        let given = points.give_points(engine, &self.guild_id).await;
        let given = given.unwrap_or_else(|error| {
            tracing::error!(%error, guild_id = %self.guild_id, "points du raid non versés");
            HashMap::new()
        });
        // Bot: the share told points that a server without clans never gave.
        for share in &mut shares {
            share.points = given.get(&share.user_id).copied().unwrap_or(0);
        }
        Ok(shares)
    }
}

struct TeamPoints<'a> {
    raid: &'a Raid,
    team: &'a Team,
    shares: &'a [Share],
}

impl PaidTogether for TeamPoints<'_> {
    const SOURCE: &'static str = source::RPG_RAID;

    fn mode(&self) -> &str {
        &self.raid.team_mode
    }

    fn team_key(&self) -> &str {
        &self.team.team_key
    }

    fn awards(&self) -> Vec<Award> {
        let awards = self.shares.iter().map(|share| Award {
            user_id: share.user_id.clone(),
            amount: share.points,
        });
        awards.collect()
    }
}

impl Share {
    fn is_paid(&self) -> bool {
        self.xp > 0 || self.coins > 0
    }

    fn is_something(&self) -> bool {
        self.is_paid() || self.points > 0
    }
}

// Bot: the team was marked as paid before its assaults were read: when that failed, nobody
// was ever paid. Marked and paid together, it is taken again at the end of the raid.
async fn pay(db: &ADb, raid: &Raid, team_id: &str) -> Result<Option<(Team, Vec<Share>)>, DbErr> {
    let settings = game_settings::of_server(db, &raid.guild_id).await?;
    let equal_share = f64::from(game_rules::in_place(&settings, "raidEqualSharePct")) / 100.0;
    let transaction = db.begin().await?;
    let team = Entity::find_by_id(team_id)
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let Some(team) = team.filter(|team| team.rewarded_at.is_none()) else {
        return Ok(None);
    };
    Entity::update_many()
        .col_expr(Column::RewardedAt, Expr::value(now()))
        .filter(Column::Id.eq(team_id))
        .exec(&transaction)
        .await?;
    let struck: Vec<(String, i32)> = search!(assault::Entity => RaidTeamId eq team_id)
        .into_select()
        .select_only()
        .columns([assault::Column::UserId, assault::Column::Damage])
        .into_tuple()
        .all(&transaction)
        .await?;
    let mut shares = shares_of(raid, &team, &struck, equal_share);
    for share in shares.iter_mut().filter(|share| share.is_paid()) {
        if let Err(error) = earn_apart(&transaction, &raid.guild_id, share).await {
            let (guild_id, user_id) = (&raid.guild_id, &share.user_id);
            tracing::error!(%error, %guild_id, %user_id, "récompense de raid non versée");
            (share.xp, share.coins) = (0, 0);
        }
    }
    transaction.commit().await?;
    Ok(Some((team, shares)))
}

/// In a transaction of its own: a member who can't be paid doesn't hold the others back.
async fn earn_apart(
    transaction: &DatabaseTransaction,
    data_id: &str,
    share: &Share,
) -> Result<(), DbErr> {
    let apart = transaction.begin().await?;
    characters::earn(&apart, data_id, &share.user_id, share.coins, share.xp).await?;
    apart.commit().await
}

/// In the order of the members: two teams paid at once can't block each other.
// Bot: the coins were given along the shares of experience, and a raid that gives none
// didn't pay its coins either.
fn shares_of(raid: &Raid, team: &Team, struck: &[(String, i32)], equal_share: f64) -> Vec<Share> {
    let part = if team.remaining_health <= 0 {
        1.0
    } else {
        f64::from(Ord::clamp(raid.consolation_share, 0, 100)) / 100.0
    };
    let shared = |reward: i32| -> HashMap<&str, i32> {
        let whole = raid.health().envelope(reward, team.member_count);
        // Smaller than the envelope, which is an i32.
        let whole = rounded(f64::from(whole) * part) as i32;
        let assaults = struck.iter().map(|(id, damage)| (id.as_str(), *damage));
        shared_out(assaults, whole, equal_share)
            .into_iter()
            .collect()
    };
    let (xp, coins, points) = (
        shared(raid.xp_reward),
        shared(raid.coin_reward),
        shared(raid.clan_points),
    );
    let of =
        |shares: &HashMap<&str, i32>, id: &str| i64::from(shares.get(id).copied().unwrap_or(0));
    let members: BTreeSet<&str> = struck.iter().map(|(id, _)| id.as_str()).collect();
    let shares = members.into_iter().map(|id| Share {
        user_id: id.to_string(),
        xp: of(&xp, id),
        coins: of(&coins, id),
        points: of(&points, id),
    });
    shares.filter(Share::is_something).collect()
}
