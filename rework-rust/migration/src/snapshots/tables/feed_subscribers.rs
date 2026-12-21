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
                    .table(Alias::new("feed_subscribers"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("feedId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("feed_subscribers_feedId_fkey")
                    .from(Alias::new("feed_subscribers"), Alias::new("feedId"))
                    .to(Alias::new("feeds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("feed_subscribers_feedId_userId_key")
                    .table(Alias::new("feed_subscribers"))
                    .col(Alias::new("feedId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("feed_subscribers"))
                    .name("feed_subscribers_feedId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("feed_subscribers_feedId_userId_key").table(Alias::new("feed_subscribers")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("feed_subscribers"))
                .to_owned())
            .await?;
        Ok(())
}
}
