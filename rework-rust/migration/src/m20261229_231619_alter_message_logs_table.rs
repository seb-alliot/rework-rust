// runique: from m20261221_172249_create_message_logs_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::create_extension(manager, "pg_trgm").await?;

        manager
            .create_index(
                Index::create()
                    .name("message_logs_content_trgm_idx")
                    .table(Alias::new("message_logs"))
                    .index_type(IndexType::Custom(Alias::new("gin").into_iden()))
                    .col(
                        IndexColumn::from(Alias::new("content"))
                            .with_operator_class(Alias::new("gin_trgm_ops")),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "message_logs",
            "message_logs_content_trgm_idx",
        )
        .await?;
        Ok(())
    }
}
