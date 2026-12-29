// runique: from m20261221_172249_create_staff_activities_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "staff_activities",
            "idx_staff_activities_staffUserId",
        )
        .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_activities_staffUserId_activityDate_idx")
                    .table(Alias::new("staff_activities"))
                    .col(Alias::new("staffUserId"))
                    .col(Alias::new("activityDate"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "staff_activities",
            "staff_activities_staffUserId_activityDate_idx",
        )
        .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_activities_staffUserId")
                    .table(Alias::new("staff_activities"))
                    .col(Alias::new("staffUserId"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
