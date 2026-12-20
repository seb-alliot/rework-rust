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
                    .table(Alias::new("channel_health_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("alert_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("split_mode")).string().not_null().default("NOTIFY"))
                    .col(ColumnDef::new(Alias::new("archive_mode")).string().not_null().default("NOTIFY"))
                    .col(ColumnDef::new(Alias::new("analysis_period_days")).integer().not_null().default(14))
                    .col(ColumnDef::new(Alias::new("overload_msg_per_hour")).integer().not_null().default(120))
                    .col(ColumnDef::new(Alias::new("overload_unique_users")).integer().not_null().default(80))
                    .col(ColumnDef::new(Alias::new("underused_msg_per_day")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("underused_unique_users")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("dead_msg_per_week")).integer().not_null().default(2))
                    .col(ColumnDef::new(Alias::new("excluded_channel_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("archive_category_id")).string().null())
                    .col(ColumnDef::new(Alias::new("split_name_template")).string().not_null().default("{name}-{number}"))
                    .col(ColumnDef::new(Alias::new("weekly_digest_enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("weekly_digest_day")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("channel_health_configs_guild_id_guilds_fkey")
                    .from(Alias::new("channel_health_configs"), Alias::new("guild_id"))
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
                    .table(Alias::new("channel_health_configs"))
                    .name("channel_health_configs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("channel_health_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
