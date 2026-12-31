// runique: from m20261221_172249_create_codepolicerulecategory_enum
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_enum_type(manager, "\"CodePoliceRuleCategory\"")
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::create_enum_type(
            manager,
            "\"CodePoliceRuleCategory\"",
            &["SIGNAL", "DANGER", "LANGUAGE_FEEDBACK"],
        )
        .await?;
        Ok(())
    }
}
