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
                    .table(Alias::new("tag_automod_events"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userTag")).string().null())
                    .col(ColumnDef::new(Alias::new("tagGuildId")).string().null())
                    .col(ColumnDef::new(Alias::new("tag")).string().null())
                    .col(ColumnDef::new(Alias::new("trigger")).string().not_null())
                    .col(ColumnDef::new(Alias::new("ruleId")).string().null())
                    .col(ColumnDef::new(Alias::new("waveId")).string().null())
                    .col(ColumnDef::new(Alias::new("action")).string().not_null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null())
                    .col(ColumnDef::new(Alias::new("detail")).string().null())
                    .col(ColumnDef::new(Alias::new("dueAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("escalateAction")).string().null())
                    .col(ColumnDef::new(Alias::new("escalateDurationMin")).integer().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tag_automod_events_guildId_createdAt_idx")
                    .table(Alias::new("tag_automod_events"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tag_automod_events_guildId_tagGuildId_idx")
                    .table(Alias::new("tag_automod_events"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("tagGuildId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tag_automod_events_status_dueAt_idx")
                    .table(Alias::new("tag_automod_events"))
                    .col(Alias::new("status"))
                    .col(Alias::new("dueAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("tag_automod_events_guildId_createdAt_idx").table(Alias::new("tag_automod_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("tag_automod_events_guildId_tagGuildId_idx").table(Alias::new("tag_automod_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("tag_automod_events_status_dueAt_idx").table(Alias::new("tag_automod_events")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("tag_automod_events"))
                .to_owned())
            .await?;
        Ok(())
}
}
