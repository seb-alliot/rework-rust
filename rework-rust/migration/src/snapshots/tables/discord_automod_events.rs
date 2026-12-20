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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("rule_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("rule_name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("trigger_type")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("action")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("keyword")).string().null())
                    .col(ColumnDef::new(Alias::new("content")).string().null())
                    .col(ColumnDef::new(Alias::new("managed")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_discord_automod_events_guild_id_created_at")
                    .table(Alias::new("discord_automod_events"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_discord_automod_events_guild_id_user_id_created_at")
                    .table(Alias::new("discord_automod_events"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_discord_automod_events_guild_id_rule_id_created_at")
                    .table(Alias::new("discord_automod_events"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("rule_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("idx_discord_automod_events_guild_id_created_at").table(Alias::new("discord_automod_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_discord_automod_events_guild_id_user_id_created_at").table(Alias::new("discord_automod_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_discord_automod_events_guild_id_rule_id_created_at").table(Alias::new("discord_automod_events")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("discord_automod_events"))
                .to_owned())
            .await?;
        Ok(())
}
}
