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
                    .table(Alias::new("site_page_revisions"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("page_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(ColumnDef::new(Alias::new("content")).json().not_null())
                    .col(ColumnDef::new(Alias::new("author_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("note")).string().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("site_page_revisions_page_id_site_pages_fkey")
                    .from(Alias::new("site_page_revisions"), Alias::new("page_id"))
                    .to(Alias::new("site_pages"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_site_page_revisions_page_id_created_at")
                    .table(Alias::new("site_page_revisions"))
                    .col(Alias::new("page_id"))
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
                    .table(Alias::new("site_page_revisions"))
                    .name("site_page_revisions_page_id_site_pages_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_site_page_revisions_page_id_created_at").table(Alias::new("site_page_revisions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("site_page_revisions"))
                .to_owned())
            .await?;
        Ok(())
}
}
