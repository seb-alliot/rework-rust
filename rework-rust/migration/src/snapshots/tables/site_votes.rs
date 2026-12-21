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
                    .table(Alias::new("site_votes"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("voteSiteId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("window")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("source")).string().not_null())
                    .col(ColumnDef::new(Alias::new("coins")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("xp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("site_votes_voteSiteId_fkey")
                    .from(Alias::new("site_votes"), Alias::new("voteSiteId"))
                    .to(Alias::new("site_vote_sites"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("site_votes_window_key")
                    .table(Alias::new("site_votes"))
                    .col(Alias::new("voteSiteId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("window"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("site_votes_guildId_createdAt_idx")
                    .table(Alias::new("site_votes"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("site_votes_guildId_userId_createdAt_idx")
                    .table(Alias::new("site_votes"))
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
                    .table(Alias::new("site_votes"))
                    .name("site_votes_voteSiteId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("site_votes_window_key").table(Alias::new("site_votes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("site_votes_guildId_createdAt_idx").table(Alias::new("site_votes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("site_votes_guildId_userId_createdAt_idx").table(Alias::new("site_votes")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("site_votes"))
                .to_owned())
            .await?;
        Ok(())
}
}
