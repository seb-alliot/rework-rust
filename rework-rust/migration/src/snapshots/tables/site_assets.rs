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
                    .col(ColumnDef::new(Alias::new("site_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("file_name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("storage_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("mime_type")).string().not_null())
                    .col(ColumnDef::new(Alias::new("size_bytes")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("width")).integer().null())
                    .col(ColumnDef::new(Alias::new("height")).integer().null())
                    .col(ColumnDef::new(Alias::new("sha256")).string().not_null())
                    .col(ColumnDef::new(Alias::new("uploaded_by_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("site_assets_site_id_community_sites_fkey")
                    .from(Alias::new("site_assets"), Alias::new("site_id"))
                    .to(Alias::new("community_sites"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("site_assets_site_id_sha256_uniq")
                    .table(Alias::new("site_assets"))
                    .col(Alias::new("site_id"))
                    .col(Alias::new("sha256"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_site_assets_site_id_created_at")
                    .table(Alias::new("site_assets"))
                    .col(Alias::new("site_id"))
                    .col(Alias::new("created_at"))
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
                    .name("site_assets_site_id_community_sites_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("site_assets_site_id_sha256_uniq").table(Alias::new("site_assets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_site_assets_site_id_created_at").table(Alias::new("site_assets")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("site_assets"))
                .to_owned())
            .await?;
        Ok(())
}
}
