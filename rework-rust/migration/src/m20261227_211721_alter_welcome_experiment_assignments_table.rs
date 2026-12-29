// runique: from m20261221_172249_create_welcome_experiment_assignments_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_index(
                Index::create()
                    .name("welcome_experiment_assignments_guildId_idx")
                    .table(Alias::new("welcome_experiment_assignments"))
                    .col(Alias::new("guildId"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "welcome_experiment_assignments",
            "welcome_experiment_assignments_guildId_idx",
        )
        .await?;
        Ok(())
    }
}
