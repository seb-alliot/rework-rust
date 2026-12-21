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
                    .table(Alias::new("site_auto_posts"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("key")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("siteId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("pageId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("site_auto_posts_pageId_fkey")
                    .from(Alias::new("site_auto_posts"), Alias::new("pageId"))
                    .to(Alias::new("site_pages"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("site_auto_posts_siteId_idx")
                    .table(Alias::new("site_auto_posts"))
                    .col(Alias::new("siteId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_site_auto_posts_pageId")
                    .table(Alias::new("site_auto_posts"))
                    .col(Alias::new("pageId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("site_auto_posts"))
                    .name("site_auto_posts_pageId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("site_auto_posts_siteId_idx").table(Alias::new("site_auto_posts")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_site_auto_posts_pageId").table(Alias::new("site_auto_posts")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("site_auto_posts"))
                .to_owned())
            .await?;
        Ok(())
}
}
