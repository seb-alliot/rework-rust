// runique: from m20261224_004349_alter_economy_configs_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("marketMaxDurationHours"))
                            .integer()
                            .not_null()
                            .default(168),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("marketMaxListings"))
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
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("marketMinUnitPrice"))
                            .integer()
                            .not_null()
                            .default(1),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("marketMaxUnitPrice"))
                            .integer()
                            .not_null()
                            .default(100000000),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("marketBlockedItemIds"))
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
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("marketLockBidAuctions"))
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
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("marketBidStepPercent"))
                            .integer()
                            .not_null()
                            .default(5),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("marketAntiSnipeMin"))
                            .integer()
                            .not_null()
                            .default(5),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("marketDmEnabled"))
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
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("marketAnnounceChannelId"))
                            .string()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("marketAnnounceListings"))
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
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("marketBigSalePrice"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "marketBigSalePrice",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "marketAnnounceListings",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "marketAnnounceChannelId",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "economy_configs", "marketDmEnabled")
            .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "marketAntiSnipeMin",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "marketBidStepPercent",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "marketLockBidAuctions",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "marketBlockedItemIds",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "marketMaxUnitPrice",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "marketMinUnitPrice",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "marketMaxListings",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "marketMaxDurationHours",
        )
        .await?;
        Ok(())
    }
}
