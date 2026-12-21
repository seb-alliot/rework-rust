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
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null().default("Configuration"))
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("position")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("trigger")).string().not_null().default("all"))
                    .col(ColumnDef::new(Alias::new("conditions")).json().null())
                    .col(ColumnDef::new(Alias::new("namingMode")).string().not_null().default("author_first_line"))
                    .col(ColumnDef::new(Alias::new("namingRules")).json().null())
                    .col(ColumnDef::new(Alias::new("archiveMinutes")).integer().not_null().default(1440))
                    .col(ColumnDef::new(Alias::new("renamePermission")).string().not_null().default("moderators"))
                    .col(ColumnDef::new(Alias::new("allowBots")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("threadCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("rejectAction")).string().not_null().default("keep"))
                    .col(ColumnDef::new(Alias::new("rejectDelaySeconds")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("rejectMessage")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("auto_thread_configs_guildId_fkey")
                    .from(Alias::new("auto_thread_configs"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("auto_thread_configs_guildId_channelId_position_idx")
                    .table(Alias::new("auto_thread_configs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("channelId"))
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
                    .name("auto_thread_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("auto_thread_configs_guildId_channelId_position_idx").table(Alias::new("auto_thread_configs")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("auto_thread_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
