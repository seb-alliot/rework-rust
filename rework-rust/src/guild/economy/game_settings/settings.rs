//! `GET /economy/config`: the settings of the game, with the three modules
//! the page needs to know about and that live elsewhere.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use crate::enter;
use base_database::db::read_column;
use base_web::response::Failure;
use base_writing::format::merged;
use entities_games::economy_config::{ActiveModel, Entity, Model};
use entities_progression::level_config;
use entities_servers::guild;
use guild_core::{access::InGuild, network::data_server};

/// The settings of a server, written with the defaults of the database the
/// first time they are read. Two requests may write them at once: the second
/// one changes nothing.
pub(crate) async fn of_server(db: &ADb, data_id: &str) -> Result<Model, DbErr> {
    if let Some(settings) = Entity::find_by_id(data_id.to_string()).one(db).await? {
        return Ok(settings);
    }
    Entity::insert_many([ActiveModel {
        guild_id: Set(data_id.to_string()),
        ..Default::default()
    }])
    .on_conflict_do_nothing()
    .exec_without_returning(db)
    .await?;
    Entity::find_by_id(data_id.to_string())
        .one(db)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("economy_configs {data_id}")))
}

fn settings_as_json(settings: &Model) -> Value {
    merged([
        json!({
            "guildId": settings.guild_id,
            "enabled": settings.enabled,
            "rpgEnabled": settings.rpg_enabled,
            "guildsEnabled": settings.guilds_enabled,
            "shopEnabled": settings.shop_enabled,
            "currencyName": settings.currency_name,
            "currencyEmoji": settings.currency_emoji,
            "currencyIcon": settings.currency_icon,
            "dailyRewardMin": settings.daily_reward_min,
            "dailyRewardMax": settings.daily_reward_max,
            "dailyCooldownHour": settings.daily_cooldown_hour,
            "workRewardMin": settings.work_reward_min,
            "workRewardMax": settings.work_reward_max,
            "workLevelBonus": settings.work_level_bonus,
            "workCooldownMin": settings.work_cooldown_min,
            "workXpReward": settings.work_xp_reward,
            "adventureCooldownMin": settings.adventure_cooldown_min,
            "maxEnergy": settings.max_energy,
            "energyRecoveryPerHour": settings.energy_recovery_per_hour,
            "fightCooldownSec": settings.fight_cooldown_sec,
            "bossCooldownMin": settings.boss_cooldown_min,
            "huntEnergyPercent": settings.hunt_energy_percent,
            "huntCooldownPercent": settings.hunt_cooldown_percent,
            "firstKillAnnounce": settings.first_kill_announce,
            "firstKillChannelId": settings.first_kill_channel_id,
        }),
        json!({
            "maxBetAmount": settings.max_bet_amount,
            "maxDailyBets": settings.max_daily_bets,
            "maxTransferAmount": settings.max_transfer_amount,
            "transferCooldownMin": settings.transfer_cooldown_min,
            "marketplaceTaxPercent": settings.marketplace_tax_percent,
            "blackMarketEnabled": settings.black_market_enabled,
            "blackMarketIntervalDays": settings.black_market_interval_days,
            "blackMarketDurationMin": settings.black_market_duration_min,
            "blackMarketOfferCount": settings.black_market_offer_count,
            "blackMarketMaxQuantity": settings.black_market_max_quantity,
            "blackMarketDiscountMin": settings.black_market_discount_min,
            "blackMarketDiscountMax": settings.black_market_discount_max,
            "blackMarketAnnounce": settings.black_market_announce,
            "blackMarketChannelId": settings.black_market_channel_id,
            "blackMarketRoleId": settings.black_market_role_id,
            "bossDifficulty": settings.boss_difficulty,
            "monsterDifficulty": settings.monster_difficulty,
            "shopDifficulty": settings.shop_difficulty,
        }),
        json!({
            "raidEnabled": settings.raid_enabled,
            "raidAutoSchedule": settings.raid_auto_schedule,
            "raidTeamMode": settings.raid_team_mode,
            "raidBossName": settings.raid_boss_name,
            "raidHealthPerMember": settings.raid_health_per_member,
            "raidHealthFloor": settings.raid_health_floor,
            "raidHealthCap": settings.raid_health_cap,
            "raidAssaultsPerMember": settings.raid_assaults_per_member,
            "raidBoughtAssaultsMax": settings.raid_bought_assaults_max,
            "raidConsolationShare": settings.raid_consolation_share,
            "raidEnergyCost": settings.raid_energy_cost,
            "raidWeekday": settings.raid_weekday,
            "raidHour": settings.raid_hour,
            "raidDurationHours": settings.raid_duration_hours,
            "raidXpReward": settings.raid_xp_reward,
            "raidCoinReward": settings.raid_coin_reward,
            "raidClanPoints": settings.raid_clan_points,
            "raidAnnounce": settings.raid_announce,
            "raidChannelId": settings.raid_channel_id,
            "raidRoleId": settings.raid_role_id,
        }),
    ])
}

/// The settings with the modules beside the game. Clans are a setting of the
/// server and levels have their own: both are read on the server itself, even
/// inside a network.
pub(crate) async fn with_modules(
    db: &ADb,
    guild_id: &str,
    settings: &Model,
) -> Result<Value, DbErr> {
    let clans = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            guild::Column::ClansEnabled,
            guild::Column::ClanPointsFromRpg,
        ])
        .into_tuple::<(bool, bool)>()
        .one(db);
    let levels = read_column::<level_config::Entity, bool>(
        db,
        level_config::Column::Enabled,
        (level_config::Column::GuildId, guild_id),
    );
    let (clans, levels) = tokio::try_join!(clans, levels)?;
    let (clans_enabled, clan_points_from_rpg) = clans.unwrap_or_default();

    let mut config = settings_as_json(settings);
    config["clansEnabled"] = clans_enabled.into();
    config["clanPointsFromRpg"] = clan_points_from_rpg.into();
    config["levelingEnabled"] = levels.unwrap_or(false).into();
    Ok(config)
}

/// `GET /economy/config`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let settings = of_server(db, &data_id).await?;
    let config = with_modules(db, &member.guild_id, &settings).await?;
    Ok(Json(json!({ "config": config })).into_response())
}
