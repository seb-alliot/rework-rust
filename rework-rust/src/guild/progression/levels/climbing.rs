//! What climbing a level leads to: points for the member's clan, the roles of
//! the levels and a message. The coins are already paid, with the level.
use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, utils::aliases::ADb};

use super::{Curve, LevelSettings, level_message, reward_roles};
use crate::{
    clans::{
        contributions::{self, Points, source},
        main_account,
        member_points::clan_among,
        of_server,
    },
    is_running,
};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::data_server::data_server;
use base_discord::server_content::server::{self, Member};
use entities_games::economy_config;
use entities_servers::guild;

const ECONOMY: &str = "economy";
const COINS_PER_LEVEL: i64 = 20;
/// What a climb gives a clan at most.
const MOST_CLAN_POINTS: i64 = 1_000_000;
/// The first level has none below to measure what it asks.
const LOWEST_REFERENCE: i64 = 2;

/// The coins a climb pays, and how the server names them.
#[derive(Clone)]
pub struct CoinReward {
    pub amount: i64,
    pub emoji: String,
    pub currency: String,
}

pub(super) struct Climb<'a> {
    pub from: i64,
    pub to: i64,
    pub coins: Option<CoinReward>,
    pub channel_id: Option<&'a str>,
    /// Whether the clan gains from it: not from what the staff corrects.
    pub feeds_clan: bool,
}

/// The coins of a climb to `level`.
pub fn coins_for(level: i64) -> i64 {
    level * COINS_PER_LEVEL
}

/// All the coins the climbs up to `level` paid.
pub fn coins_up_to(level: i64) -> i64 {
    let level = Ord::max(0, level);
    COINS_PER_LEVEL / 2 * level * (level + 1)
}

/// The coins of the server, their amount left to count; `None` when it has no
/// economy. One that can't be read doesn't hold the level back.
pub(super) async fn coins_of_server(db: &ADb, guild_id: &str, data_id: &str) -> Option<CoinReward> {
    match try_coins(db, guild_id, data_id).await {
        Ok(coins) => coins,
        Err(error) => {
            tracing::error!(%error, guild_id, "économie illisible, niveau sans pièces");
            None
        }
    }
}

async fn try_coins(db: &ADb, guild_id: &str, data_id: &str) -> Result<Option<CoinReward>, DbErr> {
    if !is_running(db, guild_id, ECONOMY).await? {
        return Ok(None);
    }
    let chosen: Option<(bool, String, String)> = economy_config::Entity::find_by_id(data_id)
        .select_only()
        .columns([
            economy_config::Column::Enabled,
            economy_config::Column::CurrencyEmoji,
            economy_config::Column::CurrencyName,
        ])
        .into_tuple()
        .one(db)
        .await?;
    Ok(chosen
        .filter(|(is_open, ..)| *is_open)
        .map(|(_, emoji, currency)| CoinReward {
            amount: 0,
            emoji,
            currency,
        }))
}

/// Tells of the climb and gives what it brings. The level is saved: whatever
/// fails here is only logged.
pub(super) async fn follow(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    climb: Climb<'_>,
    settings: &LevelSettings,
) {
    let db = &engine.db;
    // Even for who just left: they did climb. The bot follows it for the
    // quests, the achievements and the automations.
    let climbed = BusinessEvent::LevelUp {
        user_id: user_id.to_string(),
        previous_level: climb.from,
        level: climb.to,
    };
    announce(guild_id, &climbed);

    let member = match server::member(guild_id, user_id).await {
        Ok(member) => member,
        Err(error) => {
            tracing::error!(%error, guild_id, user_id, "membre illisible, montée de niveau non suivie");
            return;
        }
    };
    let Some(member) = member.as_ref() else {
        return;
    };

    if climb.feeds_clan
        && let Err(error) = give_to_clan(db, guild_id, member, &climb, &settings.curve).await
    {
        tracing::error!(%error, guild_id, user_id, "points de clan de la montée non versés");
    }
    match reward_roles::of_server(db, guild_id).await {
        Ok(rewards) => {
            let stacks = settings.stacks_roles;
            reward_roles::set_for_level(guild_id, member, &rewards, stacks, climb.to).await;
        }
        Err(error) => tracing::error!(%error, guild_id, user_id, "rôles de niveau illisibles"),
    }
    level_message::send(db, guild_id, member, &climb, settings).await;
}

/// How the server pays the clans for the levels.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct ClanReward {
    clans_enabled: bool,
    current_clan_season: i32,
    clan_xp_from_level_up: bool,
    clan_xp_per_level_up: i32,
    clan_xp_level_up_proportional: bool,
    clan_xp_reference_level: i32,
}

impl ClanReward {
    /// The points of a climb. In proportion to the XP it asked, the amount the
    /// server set is the one of its level of reference.
    fn points(&self, from: i64, to: i64, curve: &Curve) -> i64 {
        let base = i64::from(self.clan_xp_per_level_up);
        if to <= from || base <= 0 {
            return 0;
        }
        // The very first gain climbs to a level that asks nothing: unpaid, or
        // each newcomer would bring points.
        let asked = curve.xp_for(to - 1) - curve.xp_for(Ord::max(0, from) - 1);
        if asked <= 0 {
            return 0;
        }
        let flat = Ord::min(base, MOST_CLAN_POINTS);
        if !self.clan_xp_level_up_proportional {
            return flat;
        }
        let reference = Ord::max(LOWEST_REFERENCE, i64::from(self.clan_xp_reference_level));
        let usual = curve.xp_for(reference - 1) - curve.xp_for(reference - 2);
        if usual <= 0 {
            return flat;
        }
        let points = (base as f64 * asked as f64 / usual as f64).round() as i64;
        points.clamp(0, MOST_CLAN_POINTS)
    }
}

async fn give_to_clan(
    db: &ADb,
    guild_id: &str,
    member: &Member,
    climb: &Climb<'_>,
    curve: &Curve,
) -> Result<(), DbErr> {
    let reward: Option<ClanReward> = guild::Entity::find_by_id(guild_id)
        .into_partial_model()
        .one(db)
        .await?;
    let Some(reward) = reward.filter(|reward| reward.clans_enabled && reward.clan_xp_from_level_up)
    else {
        return Ok(());
    };
    let points = reward.points(climb.from, climb.to, curve);
    if points <= 0 {
        return Ok(());
    }
    let data_id = data_server(db, guild_id).await;
    let clans = of_server(db, &data_id).await?;
    let Some(clan) = clan_among(&clans, member) else {
        return Ok(());
    };
    let account = main_account(db, &data_id, member.id()).await?;
    let points = Points::new(&clan.id, &account, reward.current_clan_season, points);
    // The journal shows the whole gain: what repaid a debt has its own line,
    // below zero.
    contributions::credit(
        db,
        guild_id,
        points,
        source::XP,
        |credited| credited.granted + credited.debt_repaid,
        None,
    )
    .await?;
    Ok(())
}
