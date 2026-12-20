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
                    .table(Alias::new("rpg_raids"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("boss_id")).string().null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("SCHEDULED"))
                    .col(ColumnDef::new(Alias::new("team_mode")).string().not_null().default("CLAN"))
                    .col(ColumnDef::new(Alias::new("boss_name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("boss_emoji")).string().not_null())
                    .col(ColumnDef::new(Alias::new("boss_level")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("boss_attack")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("boss_defense")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("boss_speed")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("boss_spells")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("health_per_member")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("health_floor")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("health_cap")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("assaults_per_member")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("bought_assaults_max")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("consolation_share")).integer().not_null().default(25))
                    .col(ColumnDef::new(Alias::new("energy_cost")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("xp_reward")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("coin_reward")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("clan_points")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("opens_at")).timestamp_with_time_zone().not_null())
                    .col(ColumnDef::new(Alias::new("closes_at")).timestamp_with_time_zone().not_null())
                    .col(ColumnDef::new(Alias::new("announced_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("resolved_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("announce_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("announce_message_id")).string().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_raids_guild_id_guilds_fkey")
                    .from(Alias::new("rpg_raids"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_raids_boss_id_rpg_raid_bosses_fkey")
                    .from(Alias::new("rpg_raids"), Alias::new("boss_id"))
                    .to(Alias::new("rpg_raid_bosses"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_raids_guild_id_opens_at")
                    .table(Alias::new("rpg_raids"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("opens_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_raids_guild_id_status")
                    .table(Alias::new("rpg_raids"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_raids_boss_id")
                    .table(Alias::new("rpg_raids"))
                    .col(Alias::new("boss_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_raids"))
                    .name("rpg_raids_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_raids"))
                    .name("rpg_raids_boss_id_rpg_raid_bosses_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_raids_guild_id_opens_at").table(Alias::new("rpg_raids")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_raids_guild_id_status").table(Alias::new("rpg_raids")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_raids_boss_id").table(Alias::new("rpg_raids")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_raids"))
                .to_owned())
            .await?;
        Ok(())
}
}
