// runique: from m20261224_004349_alter_welcome_configs_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("welcome_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("leaveImageEnabled"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("welcome_configs"))
                    .add_column(ColumnDef::new(Alias::new("leaveImageUrl")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("welcome_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("welcomeCardDesign"))
                            .json()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("welcome_configs"))
                    .add_column(ColumnDef::new(Alias::new("boostCardDesign")).json().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("welcome_configs"))
                    .add_column(ColumnDef::new(Alias::new("leaveCardDesign")).json().null())
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(manager, "welcome_configs", "leaveCardDesign")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "welcome_configs", "boostCardDesign")
            .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "welcome_configs",
            "welcomeCardDesign",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "welcome_configs", "leaveImageUrl")
            .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "welcome_configs",
            "leaveImageEnabled",
        )
        .await?;
        Ok(())
    }
}
