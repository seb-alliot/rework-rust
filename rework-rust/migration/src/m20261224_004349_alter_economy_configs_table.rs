// runique: from m20261221_172249_create_economy_configs_table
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
                        ColumnDef::new(Alias::new("arenaEnabled"))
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
                        ColumnDef::new(Alias::new("arenaMinLevel"))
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
                        ColumnDef::new(Alias::new("arenaEnergyCost"))
                            .integer()
                            .not_null()
                            .default(20),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("arenaCooldownMin"))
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
                        ColumnDef::new(Alias::new("reclassCost"))
                            .integer()
                            .not_null()
                            .default(2500),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("respecCost"))
                            .integer()
                            .not_null()
                            .default(1500),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("disenchantCost"))
                            .integer()
                            .not_null()
                            .default(750),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("classUnlockLevel"))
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
                        ColumnDef::new(Alias::new("statPointsPerLevel"))
                            .integer()
                            .not_null()
                            .default(3),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("dailyStreakEarlyStepPct"))
                            .integer()
                            .not_null()
                            .default(10),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("dailyStreakEarlyDays"))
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
                        ColumnDef::new(Alias::new("dailyStreakLateStepPct"))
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
                        ColumnDef::new(Alias::new("dailyStreakMaxBonusPct"))
                            .integer()
                            .not_null()
                            .default(100),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("firstWinBonusPct"))
                            .integer()
                            .not_null()
                            .default(50),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("dungeonIdleTimeoutMin"))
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
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("dungeonsPerGuildMax"))
                            .integer()
                            .not_null()
                            .default(20),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("raidEqualSharePct"))
                            .integer()
                            .not_null()
                            .default(30),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("fishWeightCommon"))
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
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("fishWeightUncommon"))
                            .integer()
                            .not_null()
                            .default(25),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("fishWeightRare"))
                            .integer()
                            .not_null()
                            .default(10),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("fishWeightEpic"))
                            .integer()
                            .not_null()
                            .default(4),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("fishWeightLegendary"))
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
                        ColumnDef::new(Alias::new("campaignEnabled"))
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
                        ColumnDef::new(Alias::new("campaignRewardPct"))
                            .integer()
                            .not_null()
                            .default(100),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("campaignTargetPct"))
                            .integer()
                            .not_null()
                            .default(100),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("villageEnabled"))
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
                        ColumnDef::new(Alias::new("guildBuildingCostPct"))
                            .integer()
                            .not_null()
                            .default(100),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("guildShopDiscountCapPct"))
                            .integer()
                            .not_null()
                            .default(30),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("guildForgeSuccessCapPct"))
                            .integer()
                            .not_null()
                            .default(15),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("guildXpBonusCapPct"))
                            .integer()
                            .not_null()
                            .default(50),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("economy_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("guildCoinBonusCapPct"))
                            .integer()
                            .not_null()
                            .default(50),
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
            "guildCoinBonusCapPct",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "guildXpBonusCapPct",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "guildForgeSuccessCapPct",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "guildShopDiscountCapPct",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "guildBuildingCostPct",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "economy_configs", "villageEnabled")
            .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "campaignTargetPct",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "campaignRewardPct",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "economy_configs", "campaignEnabled")
            .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "fishWeightLegendary",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "economy_configs", "fishWeightEpic")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "economy_configs", "fishWeightRare")
            .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "fishWeightUncommon",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "fishWeightCommon",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "raidEqualSharePct",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "dungeonsPerGuildMax",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "dungeonIdleTimeoutMin",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "firstWinBonusPct",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "dailyStreakMaxBonusPct",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "dailyStreakLateStepPct",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "dailyStreakEarlyDays",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "dailyStreakEarlyStepPct",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "statPointsPerLevel",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "classUnlockLevel",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "economy_configs", "disenchantCost")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "economy_configs", "respecCost")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "economy_configs", "reclassCost")
            .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "economy_configs",
            "arenaCooldownMin",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "economy_configs", "arenaEnergyCost")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "economy_configs", "arenaMinLevel")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "economy_configs", "arenaEnabled")
            .await?;
        Ok(())
    }
}
