// runique: from m20261221_172249_create_welcome_configs_table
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
                        ColumnDef::new(Alias::new("welcomeLayout"))
                            .string()
                            .not_null()
                            .default("TEXT"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("welcome_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("welcomeCardBackground"))
                            .string()
                            .not_null()
                            .default("KOTBO"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("welcome_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("welcomeCardColor"))
                            .string()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("welcome_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("welcomeExtraMessages"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("welcome_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("welcomePingMember"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("welcome_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("welcomeButtons"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("welcome_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("welcomeDeleteOnLeave"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(
            manager,
            "welcome_configs",
            "welcomeDeleteOnLeave",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "welcome_configs", "welcomeButtons")
            .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "welcome_configs",
            "welcomePingMember",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "welcome_configs",
            "welcomeExtraMessages",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "welcome_configs",
            "welcomeCardColor",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "welcome_configs",
            "welcomeCardBackground",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "welcome_configs", "welcomeLayout")
            .await?;
        Ok(())
    }
}
