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
                    .table(Alias::new("spam_detection_samples"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("messageId")).string().null())
                    .col(ColumnDef::new(Alias::new("score")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("action")).string().not_null().default("NONE"))
                    .col(ColumnDef::new(Alias::new("shadow")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("features")).json().not_null())
                    .col(ColumnDef::new(Alias::new("contentPreview")).string().null())
                    .col(ColumnDef::new(Alias::new("label")).string().null())
                    .col(ColumnDef::new(Alias::new("decidedByUserId")).string().null())
                    .col(ColumnDef::new(Alias::new("decidedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("spam_detection_samples_guildId_fkey")
                    .from(Alias::new("spam_detection_samples"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("spam_detection_samples_guildId_createdAt_idx")
                    .table(Alias::new("spam_detection_samples"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("spam_detection_samples_guildId_label_idx")
                    .table(Alias::new("spam_detection_samples"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("label"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("spam_detection_samples_guildId_userId_createdAt_idx")
                    .table(Alias::new("spam_detection_samples"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("spam_detection_samples"))
                    .name("spam_detection_samples_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("spam_detection_samples_guildId_createdAt_idx").table(Alias::new("spam_detection_samples")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("spam_detection_samples_guildId_label_idx").table(Alias::new("spam_detection_samples")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("spam_detection_samples_guildId_userId_createdAt_idx").table(Alias::new("spam_detection_samples")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("spam_detection_samples"))
                .to_owned())
            .await?;
        Ok(())
}
}
