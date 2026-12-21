// runique: from none
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::create_enum_type(
            manager,
            "\"ChannelHealthAlertType\"",
            &[
                "SPLIT_SUGGESTED",
                "SPLIT_AUTO",
                "ARCHIVE_SUGGESTED",
                "ARCHIVE_AUTO",
                "MERGE_SUGGESTED",
            ],
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_enum_type(manager, "\"ChannelHealthAlertType\"")
            .await?;
        Ok(())
    }
}
