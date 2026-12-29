// runique: from m20261227_211721_alter_guilds_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("hideBranding"))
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
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("aiModules"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "{}")),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("confessionEnabled"))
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
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("confessionShowAuthor"))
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
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("confessionReviewEnabled"))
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
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("confessionReplyCooldownSeconds"))
                            .integer()
                            .not_null()
                            .default(60),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("funRewardCoins"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("funRewardXp"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .to_owned(),
            )
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "ticketAiApiKeyEnc")
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("ticketAiApiKeyEnc"))
                            .string()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "funRewardXp").await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "funRewardCoins").await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "guilds",
            "confessionReplyCooldownSeconds",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "confessionReviewEnabled")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "confessionShowAuthor")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "confessionEnabled")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "aiModules").await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "hideBranding").await?;
        Ok(())
    }
}
