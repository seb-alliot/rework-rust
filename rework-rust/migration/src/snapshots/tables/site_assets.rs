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
                    .table(Alias::new("site_assets"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("siteId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("fileName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("storageKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("mimeType")).string().not_null())
                    .col(ColumnDef::new(Alias::new("sizeBytes")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("width")).integer().null())
                    .col(ColumnDef::new(Alias::new("height")).integer().null())
                    .col(ColumnDef::new(Alias::new("sha256")).string().not_null())
                    .col(ColumnDef::new(Alias::new("uploadedById")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("site_assets_siteId_fkey")
                    .from(Alias::new("site_assets"), Alias::new("siteId"))
                    .to(Alias::new("community_sites"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("site_assets_siteId_sha256_key")
                    .table(Alias::new("site_assets"))
                    .col(Alias::new("siteId"))
                    .col(Alias::new("sha256"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("site_assets_siteId_createdAt_idx")
                    .table(Alias::new("site_assets"))
                    .col(Alias::new("siteId"))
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
                    .table(Alias::new("site_assets"))
                    .name("site_assets_siteId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("site_assets_siteId_sha256_key").table(Alias::new("site_assets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("site_assets_siteId_createdAt_idx").table(Alias::new("site_assets")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("site_assets"))
                .to_owned())
            .await?;
        Ok(())
}
}
