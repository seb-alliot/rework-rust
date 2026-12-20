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
                    .table(Alias::new("auto_thread_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null().default("Configuration"))
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("position")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("trigger")).string().not_null().default("all"))
                    .col(ColumnDef::new(Alias::new("conditions")).json().null())
                    .col(ColumnDef::new(Alias::new("naming_mode")).string().not_null().default("author_first_line"))
                    .col(ColumnDef::new(Alias::new("naming_rules")).json().null())
                    .col(ColumnDef::new(Alias::new("archive_minutes")).integer().not_null().default(1440))
                    .col(ColumnDef::new(Alias::new("rename_permission")).string().not_null().default("moderators"))
                    .col(ColumnDef::new(Alias::new("allow_bots")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("thread_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("reject_action")).string().not_null().default("keep"))
                    .col(ColumnDef::new(Alias::new("reject_delay_seconds")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("reject_message")).string().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("auto_thread_configs_guild_id_guilds_fkey")
                    .from(Alias::new("auto_thread_configs"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_auto_thread_configs_guild_id_channel_id_position")
                    .table(Alias::new("auto_thread_configs"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("channel_id"))
                    .col(Alias::new("position"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("auto_thread_configs"))
                    .name("auto_thread_configs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_auto_thread_configs_guild_id_channel_id_position").table(Alias::new("auto_thread_configs")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("auto_thread_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
