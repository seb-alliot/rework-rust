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
                    .table(Alias::new("discord_automod_events"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("ruleId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("ruleName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("triggerType")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("action")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(ColumnDef::new(Alias::new("keyword")).string().null())
                    .col(ColumnDef::new(Alias::new("content")).string().null())
                    .col(ColumnDef::new(Alias::new("managed")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("discord_automod_events_guildId_createdAt_idx")
                    .table(Alias::new("discord_automod_events"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("discord_automod_events_guildId_userId_createdAt_idx")
                    .table(Alias::new("discord_automod_events"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("discord_automod_events_guildId_ruleId_createdAt_idx")
                    .table(Alias::new("discord_automod_events"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("ruleId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("discord_automod_events_guildId_createdAt_idx").table(Alias::new("discord_automod_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("discord_automod_events_guildId_userId_createdAt_idx").table(Alias::new("discord_automod_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("discord_automod_events_guildId_ruleId_createdAt_idx").table(Alias::new("discord_automod_events")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("discord_automod_events"))
                .to_owned())
            .await?;
        Ok(())
}
}
