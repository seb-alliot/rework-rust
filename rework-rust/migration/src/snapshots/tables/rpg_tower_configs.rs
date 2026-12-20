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
                    .table(Alias::new("rpg_tower_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("name")).string().not_null().default("La Tour"))
                    .col(ColumnDef::new(Alias::new("emoji")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("description")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("entry_mode")).string().not_null().default("COMPRESSED"))
                    .col(ColumnDef::new(Alias::new("inherit_cap_percent")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("title_cap_percent")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("floor_growth_percent")).integer().not_null().default(8))
                    .col(ColumnDef::new(Alias::new("boss_every")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("blessing_every")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("max_blessings")).integer().not_null().default(6))
                    .col(ColumnDef::new(Alias::new("shards_per_floor")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("shards_per_room")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("death_shard_percent")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("leave_shard_percent")).integer().not_null().default(80))
                    .col(ColumnDef::new(Alias::new("weekly_shard_cap")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("idle_timeout_minutes")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("currency_name")).string().not_null().default("Éclats de Tour"))
                    .col(ColumnDef::new(Alias::new("currency_emoji")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("upgrades")).json().null())
                    .col(ColumnDef::new(Alias::new("merchant")).json().null())
                    .col(ColumnDef::new(Alias::new("layout_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("layouts")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("floors_after")).string().not_null().default("GENERATE"))
                    .col(ColumnDef::new(Alias::new("generated_fog")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("layout")).json().null())
                    .col(ColumnDef::new(Alias::new("floors_updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("skill_price")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("fountain_gold")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("daily_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("daily_paid_key")).string().null())
                    .col(ColumnDef::new(Alias::new("announce_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("season_started_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_tower_configs_guild_id_guilds_fkey")
                    .from(Alias::new("rpg_tower_configs"), Alias::new("guild_id"))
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
                    .table(Alias::new("rpg_tower_configs"))
                    .name("rpg_tower_configs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_tower_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
