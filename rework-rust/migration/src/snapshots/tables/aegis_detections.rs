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
                    .table(Alias::new("aegis_detections"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("messageId")).string().null())
                    .col(ColumnDef::new(Alias::new("authorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("targetUserId")).string().null())
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(ColumnDef::new(Alias::new("source")).string().not_null().default("MESSAGE"))
                    .col(ColumnDef::new(Alias::new("toxicity")).double().null())
                    .col(ColumnDef::new(Alias::new("emotion")).string().null())
                    .col(ColumnDef::new(Alias::new("emotionScore")).double().null())
                    .col(ColumnDef::new(Alias::new("excerpt")).string().null())
                    .col(ColumnDef::new(Alias::new("action")).string().not_null().default("NONE"))
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("PENDING"))
                    .col(ColumnDef::new(Alias::new("late")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("sanctionId")).string().null())
                    .col(ColumnDef::new(Alias::new("evidenceUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("previousSlowmode")).integer().null())
                    .col(ColumnDef::new(Alias::new("restoreAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("restoredAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("alertChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("alertMessageId")).string().null())
                    .col(ColumnDef::new(Alias::new("reviewedById")).string().null())
                    .col(ColumnDef::new(Alias::new("reviewedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("aegis_detections_guildId_fkey")
                    .from(Alias::new("aegis_detections"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("aegis_detections_guildId_createdAt_idx")
                    .table(Alias::new("aegis_detections"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("aegis_detections_guildId_status_createdAt_idx")
                    .table(Alias::new("aegis_detections"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("aegis_detections_guildId_targetUserId_createdAt_idx")
                    .table(Alias::new("aegis_detections"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("targetUserId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("aegis_detections_guildId_authorId_createdAt_idx")
                    .table(Alias::new("aegis_detections"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("authorId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("aegis_detections_restoreAt_idx")
                    .table(Alias::new("aegis_detections"))
                    .col(Alias::new("restoreAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("aegis_detections"))
                    .name("aegis_detections_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("aegis_detections_guildId_createdAt_idx").table(Alias::new("aegis_detections")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("aegis_detections_guildId_status_createdAt_idx").table(Alias::new("aegis_detections")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("aegis_detections_guildId_targetUserId_createdAt_idx").table(Alias::new("aegis_detections")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("aegis_detections_guildId_authorId_createdAt_idx").table(Alias::new("aegis_detections")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("aegis_detections_restoreAt_idx").table(Alias::new("aegis_detections")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("aegis_detections"))
                .to_owned())
            .await?;
        Ok(())
}
}
