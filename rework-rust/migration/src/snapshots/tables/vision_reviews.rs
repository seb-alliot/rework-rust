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
                    .table(Alias::new("vision_reviews"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("listId")).string().null())
                    .col(ColumnDef::new(Alias::new("matchId")).string().null())
                    .col(ColumnDef::new(Alias::new("score")).double().not_null())
                    .col(ColumnDef::new(Alias::new("authorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("messageId")).string().null())
                    .col(ColumnDef::new(Alias::new("sha256")).string().not_null())
                    .col(ColumnDef::new(Alias::new("fingerprint")).string().not_null())
                    .col(ColumnDef::new(Alias::new("thumb")).string().null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("PENDING"))
                    .col(ColumnDef::new(Alias::new("reviewMessageId")).string().null())
                    .col(ColumnDef::new(Alias::new("handledBy")).string().null())
                    .col(ColumnDef::new(Alias::new("handledAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("vision_reviews_guildId_fkey")
                    .from(Alias::new("vision_reviews"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("vision_reviews_guildId_status_idx")
                    .table(Alias::new("vision_reviews"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("vision_reviews_guildId_sha256_idx")
                    .table(Alias::new("vision_reviews"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("sha256"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("vision_reviews"))
                    .name("vision_reviews_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("vision_reviews_guildId_status_idx").table(Alias::new("vision_reviews")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("vision_reviews_guildId_sha256_idx").table(Alias::new("vision_reviews")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("vision_reviews"))
                .to_owned())
            .await?;
        Ok(())
}
}
