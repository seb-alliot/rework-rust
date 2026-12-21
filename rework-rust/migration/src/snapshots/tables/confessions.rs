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
                    .table(Alias::new("confessions"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("number")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("authorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("content")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(ColumnDef::new(Alias::new("messageId")).string().null())
                    .col(ColumnDef::new(Alias::new("revealedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("revealedBy")).string().null())
                    .col(ColumnDef::new(Alias::new("deletedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("deletedBy")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("confessions_guildId_fkey")
                    .from(Alias::new("confessions"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("confessions_guildId_number_key")
                    .table(Alias::new("confessions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("number"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("confessions_guildId_authorId_createdAt_idx")
                    .table(Alias::new("confessions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("authorId"))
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
                    .table(Alias::new("confessions"))
                    .name("confessions_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("confessions_guildId_number_key").table(Alias::new("confessions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("confessions_guildId_authorId_createdAt_idx").table(Alias::new("confessions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("confessions"))
                .to_owned())
            .await?;
        Ok(())
}
}
