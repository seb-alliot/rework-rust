// runique: from m20261221_172249_create_scam_text_samples_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_index(
                Index::create()
                    .name("scam_text_samples_global_fingerprint_key")
                    .table(Alias::new("scam_text_samples"))
                    .col(Alias::new("fingerprint"))
                    .unique()
                    .and_where(Expr::col(Alias::new("guildId")).is_null())
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "scam_text_samples",
            "scam_text_samples_global_fingerprint_key",
        )
        .await?;
        Ok(())
    }
}
