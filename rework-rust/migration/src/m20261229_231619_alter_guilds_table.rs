// runique: from m20261229_171150_alter_guilds_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_index(
                Index::create()
                    .name("guilds_accessExpiresAt_idx")
                    .table(Alias::new("guilds"))
                    .col(Alias::new("accessExpiresAt"))
                    .and_where(Expr::col(Alias::new("accessExpiresAt")).is_not_null())
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "guilds",
            "guilds_accessExpiresAt_idx",
        )
        .await?;
        Ok(())
    }
}
