//! `GET /economy/config`: the settings of the game, with the three modules
//! the page needs to know about and that live elsewhere.
use runique::prelude::Serialize;
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Map, Value},
        *,
    },
};

use super::rules;
use crate::{answer_of, enter};
use base_database::db::read_column;
use base_web::response::Failure;
use entities_games::economy_config::{ActiveModel, Entity, Model};
use entities_progression::level_config;
use entities_servers::guild;
use guild_core::{access::InGuild, network::data_server_of};

/// The settings of a server, written with the defaults of the database the
/// first time they are read. Two requests may write them at once: the second
/// one changes nothing.
pub(crate) async fn of_server(db: &ADb, data_id: &str) -> Result<Model, DbErr> {
    if let Some(settings) = search!(Entity => GuildId eq data_id.to_string())
        .first(db)
        .await?
    {
        return Ok(settings);
    }
    Entity::insert_many([ActiveModel {
        guild_id: Set(data_id.to_string()),
        ..Default::default()
    }])
    .on_conflict_do_nothing()
    .exec_without_returning(db)
    .await?;
    search!(Entity => GuildId eq data_id.to_string())
        .first(db)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("economy_configs {data_id}")))
}

/// The settings of the game, and the modules beside it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSettings<'a> {
    pub guild_id: &'a str,
    pub enabled: bool,
    pub rpg_enabled: bool,
    pub guilds_enabled: bool,
    pub shop_enabled: bool,
    pub currency_name: &'a str,
    pub currency_emoji: &'a str,
    pub currency_icon: Option<&'a str>,
    pub daily_reward_min: i32,
    pub daily_reward_max: i32,
    pub daily_cooldown_hour: i32,
    pub work_reward_min: i32,
    pub work_reward_max: i32,
    pub work_level_bonus: i32,
    pub work_cooldown_min: i32,
    pub work_xp_reward: i32,
    pub adventure_cooldown_min: i32,
    pub max_energy: i32,
    pub energy_recovery_per_hour: i32,
    pub fight_cooldown_sec: i32,
    pub boss_cooldown_min: i32,
    pub hunt_energy_percent: i32,
    pub hunt_cooldown_percent: i32,
    pub first_kill_announce: &'a str,
    pub first_kill_channel_id: Option<&'a str>,
    pub max_bet_amount: i32,
    pub max_daily_bets: i32,
    pub max_transfer_amount: i32,
    pub transfer_cooldown_min: i32,
    pub marketplace_tax_percent: i32,
    pub black_market_enabled: bool,
    pub black_market_interval_days: i32,
    pub black_market_duration_min: i32,
    pub black_market_offer_count: i32,
    pub black_market_max_quantity: i32,
    pub black_market_discount_min: i32,
    pub black_market_discount_max: i32,
    pub black_market_announce: &'a str,
    pub black_market_channel_id: Option<&'a str>,
    pub black_market_role_id: Option<&'a str>,
    pub boss_difficulty: &'a str,
    pub monster_difficulty: &'a str,
    pub shop_difficulty: &'a str,
    pub raid_enabled: bool,
    pub raid_auto_schedule: bool,
    pub raid_team_mode: &'a str,
    pub raid_boss_name: Option<&'a str>,
    pub raid_health_per_member: i32,
    pub raid_health_floor: i32,
    pub raid_health_cap: i32,
    pub raid_assaults_per_member: i32,
    pub raid_bought_assaults_max: i32,
    pub raid_consolation_share: i32,
    pub raid_energy_cost: i32,
    pub raid_weekday: i32,
    pub raid_hour: i32,
    pub raid_duration_hours: i32,
    pub raid_xp_reward: i32,
    pub raid_coin_reward: i32,
    pub raid_clan_points: i32,
    pub raid_announce: &'a str,
    pub raid_channel_id: Option<&'a str>,
    pub raid_role_id: Option<&'a str>,
    pub clans_enabled: bool,
    pub clan_points_from_rpg: bool,
    pub leveling_enabled: bool,
    #[serde(flatten)]
    pub rules: Map<String, Value>,
}

/// The settings with the modules beside the game. Clans are a setting of the
/// server and levels have their own: both are read on the server itself, even
/// inside a network.
pub(crate) async fn with_modules<'a>(
    db: &ADb,
    guild_id: &str,
    settings: &'a Model,
) -> Result<ShownSettings<'a>, DbErr> {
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

    Ok(ShownSettings {
        guild_id: &settings.guild_id,
        enabled: settings.enabled,
        rpg_enabled: settings.rpg_enabled,
        guilds_enabled: settings.guilds_enabled,
        shop_enabled: settings.shop_enabled,
        currency_name: &settings.currency_name,
        currency_emoji: &settings.currency_emoji,
        currency_icon: settings.currency_icon.as_deref(),
        daily_reward_min: settings.daily_reward_min,
        daily_reward_max: settings.daily_reward_max,
        daily_cooldown_hour: settings.daily_cooldown_hour,
        work_reward_min: settings.work_reward_min,
        work_reward_max: settings.work_reward_max,
        work_level_bonus: settings.work_level_bonus,
        work_cooldown_min: settings.work_cooldown_min,
        work_xp_reward: settings.work_xp_reward,
        adventure_cooldown_min: settings.adventure_cooldown_min,
        max_energy: settings.max_energy,
        energy_recovery_per_hour: settings.energy_recovery_per_hour,
        fight_cooldown_sec: settings.fight_cooldown_sec,
        boss_cooldown_min: settings.boss_cooldown_min,
        hunt_energy_percent: settings.hunt_energy_percent,
        hunt_cooldown_percent: settings.hunt_cooldown_percent,
        first_kill_announce: &settings.first_kill_announce,
        first_kill_channel_id: settings.first_kill_channel_id.as_deref(),
        max_bet_amount: settings.max_bet_amount,
        max_daily_bets: settings.max_daily_bets,
        max_transfer_amount: settings.max_transfer_amount,
        transfer_cooldown_min: settings.transfer_cooldown_min,
        marketplace_tax_percent: settings.marketplace_tax_percent,
        black_market_enabled: settings.black_market_enabled,
        black_market_interval_days: settings.black_market_interval_days,
        black_market_duration_min: settings.black_market_duration_min,
        black_market_offer_count: settings.black_market_offer_count,
        black_market_max_quantity: settings.black_market_max_quantity,
        black_market_discount_min: settings.black_market_discount_min,
        black_market_discount_max: settings.black_market_discount_max,
        black_market_announce: &settings.black_market_announce,
        black_market_channel_id: settings.black_market_channel_id.as_deref(),
        black_market_role_id: settings.black_market_role_id.as_deref(),
        boss_difficulty: &settings.boss_difficulty,
        monster_difficulty: &settings.monster_difficulty,
        shop_difficulty: &settings.shop_difficulty,
        raid_enabled: settings.raid_enabled,
        raid_auto_schedule: settings.raid_auto_schedule,
        raid_team_mode: &settings.raid_team_mode,
        raid_boss_name: settings.raid_boss_name.as_deref(),
        raid_health_per_member: settings.raid_health_per_member,
        raid_health_floor: settings.raid_health_floor,
        raid_health_cap: settings.raid_health_cap,
        raid_assaults_per_member: settings.raid_assaults_per_member,
        raid_bought_assaults_max: settings.raid_bought_assaults_max,
        raid_consolation_share: settings.raid_consolation_share,
        raid_energy_cost: settings.raid_energy_cost,
        raid_weekday: settings.raid_weekday,
        raid_hour: settings.raid_hour,
        raid_duration_hours: settings.raid_duration_hours,
        raid_xp_reward: settings.raid_xp_reward,
        raid_coin_reward: settings.raid_coin_reward,
        raid_clan_points: settings.raid_clan_points,
        raid_announce: &settings.raid_announce,
        raid_channel_id: settings.raid_channel_id.as_deref(),
        raid_role_id: settings.raid_role_id.as_deref(),
        clans_enabled,
        clan_points_from_rpg,
        leveling_enabled: levels.unwrap_or(false),
        rules: rules::shown(settings),
    })
}

/// `GET /economy/config`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let settings = of_server(db, &data_id).await?;
    let config = with_modules(db, &member.guild_id, &settings).await?;
    Ok(answer_of("config", config))
}
