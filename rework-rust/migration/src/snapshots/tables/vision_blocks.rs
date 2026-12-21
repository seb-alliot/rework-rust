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
                    .table(Alias::new("vision_blocks"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("authorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("listId")).string().null())
                    .col(ColumnDef::new(Alias::new("matchId")).string().null())
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(ColumnDef::new(Alias::new("similarity")).double().null())
                    .col(ColumnDef::new(Alias::new("sanction")).string().not_null())
                    .col(ColumnDef::new(Alias::new("reason")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("vision_blocks_guildId_fkey")
                    .from(Alias::new("vision_blocks"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("vision_blocks_guildId_createdAt_idx")
                    .table(Alias::new("vision_blocks"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("vision_blocks_guildId_authorId_idx")
                    .table(Alias::new("vision_blocks"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("authorId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("vision_blocks"))
                    .name("vision_blocks_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("vision_blocks_guildId_createdAt_idx").table(Alias::new("vision_blocks")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("vision_blocks_guildId_authorId_idx").table(Alias::new("vision_blocks")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("vision_blocks"))
                .to_owned())
            .await?;
        Ok(())
}
}
