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
                    .table(Alias::new("module_performance_stats"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().null())
                    .col(ColumnDef::new(Alias::new("module_name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("date_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("avg_execution_time_ms")).double().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("max_execution_time_ms")).double().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("min_execution_time_ms")).double().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("total_executions")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("error_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("error_rate")).double().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("error_types")).json().null())
                    .col(ColumnDef::new(Alias::new("success_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("success_rate")).double().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("module_performance_stats_guild_id_guilds_fkey")
                    .from(Alias::new("module_performance_stats"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("module_performance_stats_guild_id_module_name_date_key_uniq")
                    .table(Alias::new("module_performance_stats"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("module_name"))
                    .col(Alias::new("date_key"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_module_performance_stats_guild_id_date_key")
                    .table(Alias::new("module_performance_stats"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("date_key"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_module_performance_stats_module_name_date_key")
                    .table(Alias::new("module_performance_stats"))
                    .col(Alias::new("module_name"))
                    .col(Alias::new("date_key"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("module_performance_stats"))
                    .name("module_performance_stats_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("module_performance_stats_guild_id_module_name_date_key_uniq").table(Alias::new("module_performance_stats")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_module_performance_stats_guild_id_date_key").table(Alias::new("module_performance_stats")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_module_performance_stats_module_name_date_key").table(Alias::new("module_performance_stats")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("module_performance_stats"))
                .to_owned())
            .await?;
        Ok(())
}
}
