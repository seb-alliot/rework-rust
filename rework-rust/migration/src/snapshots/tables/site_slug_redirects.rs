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
                    .table(Alias::new("site_slug_redirects"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("slug")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("siteId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("site_slug_redirects_siteId_fkey")
                    .from(Alias::new("site_slug_redirects"), Alias::new("siteId"))
                    .to(Alias::new("community_sites"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("site_slug_redirects_siteId_idx")
                    .table(Alias::new("site_slug_redirects"))
                    .col(Alias::new("siteId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("site_slug_redirects"))
                    .name("site_slug_redirects_siteId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("site_slug_redirects_siteId_idx").table(Alias::new("site_slug_redirects")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("site_slug_redirects"))
                .to_owned())
            .await?;
        Ok(())
}
}
