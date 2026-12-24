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
                    .table(Alias::new("transcripts"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("html")).string().null())
                    .col(ColumnDef::new(Alias::new("data")).json().null())
                    .col(ColumnDef::new(Alias::new("format")).string().not_null().default("html"))
                    .col(ColumnDef::new(Alias::new("messageCount")).integer().null())
                    .col(ColumnDef::new(Alias::new("startMessageId")).string().null())
                    .col(ColumnDef::new(Alias::new("endMessageId")).string().null())
                    .col(ColumnDef::new(Alias::new("startTime")).date_time().null())
                    .col(ColumnDef::new(Alias::new("endTime")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null().default("messages"))
                    .col(ColumnDef::new(Alias::new("sourceId")).string().null())
                    .col(ColumnDef::new(Alias::new("title")).string().null())
                    .col(ColumnDef::new(Alias::new("notes")).json().null())
                    .col(ColumnDef::new(Alias::new("createdById")).string().null())
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("revision")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("shareToken")).string().null().unique_key())
                    .col(ColumnDef::new(Alias::new("shareExpiresAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("shareRequireLogin")).boolean().not_null().default(false))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("transcripts_guildId_createdAt_idx")
                    .table(Alias::new("transcripts"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("transcripts_guildId_kind_createdAt_idx")
                    .table(Alias::new("transcripts"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("kind"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("transcripts_sourceId_idx")
                    .table(Alias::new("transcripts"))
                    .col(Alias::new("sourceId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("transcripts_guildId_createdAt_idx").table(Alias::new("transcripts")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("transcripts_guildId_kind_createdAt_idx").table(Alias::new("transcripts")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("transcripts_sourceId_idx").table(Alias::new("transcripts")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("transcripts"))
                .to_owned())
            .await?;
        Ok(())
}
}
