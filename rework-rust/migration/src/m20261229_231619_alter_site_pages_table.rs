// runique: from m20261221_172249_create_site_pages_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_index(
                Index::create()
                    .name("site_pages_search_idx")
                    .table(Alias::new("site_pages"))
                    .index_type(IndexType::Custom(Alias::new("gin").into_iden()))
                    .col(
                        Func::cust(Alias::new("to_tsvector"))
                            .arg("simple")
                            .arg(Expr::col(Alias::new("searchText"))),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(manager, "site_pages", "site_pages_search_idx")
            .await?;
        Ok(())
    }
}
