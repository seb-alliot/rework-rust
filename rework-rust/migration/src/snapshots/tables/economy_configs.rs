// runique: column lengths recorded
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("economy_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("rpg_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("guilds_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("shop_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("currency_name")).string().not_null().default("KotboCoins"))
                    .col(ColumnDef::new(Alias::new("currency_emoji")).string().not_null().default("🪙"))
                    .col(ColumnDef::new(Alias::new("currency_icon")).string().null())
                    .col(ColumnDef::new(Alias::new("daily_reward_min")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("daily_reward_max")).integer().not_null().default(150))
                    .col(ColumnDef::new(Alias::new("daily_cooldown_hour")).integer().not_null().default(20))
                    .col(ColumnDef::new(Alias::new("work_reward_min")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("work_reward_max")).integer().not_null().default(99))
                    .col(ColumnDef::new(Alias::new("work_level_bonus")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("work_cooldown_min")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("work_xp_reward")).integer().not_null().default(15))
                    .col(ColumnDef::new(Alias::new("adventure_cooldown_min")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("max_energy")).integer().not_null().default(100))
                    .col(ColumnDef::new(Alias::new("energy_recovery_per_hour")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("fight_cooldown_sec")).integer().not_null().default(120))
                    .col(ColumnDef::new(Alias::new("boss_cooldown_min")).integer().not_null().default(2))
                    .col(ColumnDef::new(Alias::new("hunt_energy_percent")).integer().not_null().default(150))
                    .col(ColumnDef::new(Alias::new("hunt_cooldown_percent")).integer().not_null().default(200))
                    .col(ColumnDef::new(Alias::new("first_kill_announce")).string().not_null().default("NONE"))
                    .col(ColumnDef::new(Alias::new("first_kill_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("max_bet_amount")).integer().not_null().default(1000))
                    .col(ColumnDef::new(Alias::new("max_daily_bets")).integer().not_null().default(20))
                    .col(ColumnDef::new(Alias::new("max_transfer_amount")).integer().not_null().default(5000))
                    .col(ColumnDef::new(Alias::new("transfer_cooldown_min")).integer().not_null().default(15))
                    .col(ColumnDef::new(Alias::new("marketplace_tax_percent")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("black_market_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("black_market_interval_days")).integer().not_null().default(7))
                    .col(ColumnDef::new(Alias::new("black_market_duration_min")).integer().not_null().default(120))
                    .col(ColumnDef::new(Alias::new("black_market_offer_count")).integer().not_null().default(4))
                    .col(ColumnDef::new(Alias::new("black_market_max_quantity")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("black_market_discount_min")).integer().not_null().default(20))
                    .col(ColumnDef::new(Alias::new("black_market_discount_max")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("black_market_announce")).string().not_null().default("NONE"))
                    .col(ColumnDef::new(Alias::new("black_market_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("black_market_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("boss_difficulty")).string().not_null().default("NORMAL"))
                    .col(ColumnDef::new(Alias::new("monster_difficulty")).string().not_null().default("NORMAL"))
                    .col(ColumnDef::new(Alias::new("shop_difficulty")).string().not_null().default("NORMAL"))
                    .col(ColumnDef::new(Alias::new("raid_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("raid_auto_schedule")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("raid_team_mode")).string().not_null().default("CLAN"))
                    .col(ColumnDef::new(Alias::new("raid_boss_name")).string().null())
                    .col(ColumnDef::new(Alias::new("raid_health_per_member")).integer().not_null().default(920))
                    .col(ColumnDef::new(Alias::new("raid_health_floor")).integer().not_null().default(1915))
                    .col(ColumnDef::new(Alias::new("raid_health_cap")).integer().not_null().default(46000))
                    .col(ColumnDef::new(Alias::new("raid_assaults_per_member")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("raid_bought_assaults_max")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("raid_consolation_share")).integer().not_null().default(25))
                    .col(ColumnDef::new(Alias::new("raid_energy_cost")).integer().not_null().default(25))
                    .col(ColumnDef::new(Alias::new("raid_weekday")).integer().not_null().default(6))
                    .col(ColumnDef::new(Alias::new("raid_hour")).integer().not_null().default(20))
                    .col(ColumnDef::new(Alias::new("raid_duration_hours")).integer().not_null().default(24))
                    .col(ColumnDef::new(Alias::new("raid_xp_reward")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("raid_coin_reward")).integer().not_null().default(45))
                    .col(ColumnDef::new(Alias::new("raid_clan_points")).integer().not_null().default(6))
                    .col(ColumnDef::new(Alias::new("raid_announce")).string().not_null().default("CHANNEL"))
                    .col(ColumnDef::new(Alias::new("raid_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("raid_role_id")).string().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("economy_configs_guild_id_guilds_fkey")
                    .from(Alias::new("economy_configs"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("economy_configs"))
                    .name("economy_configs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("economy_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
