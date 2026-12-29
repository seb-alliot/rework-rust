// runique: from m20261221_172249_create_raid_protection_configs_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("raid_protection_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("captchaReminderDays"))
                            .array(ColumnType::Integer)
                            .null()
                            .default("{}"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("raid_protection_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("captchaReminderLastDate"))
                            .string()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("raid_protection_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("reportsGrouping"))
                            .string()
                            .not_null()
                            .default("TARGET"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("raid_protection_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("reportsGroupingWindowH"))
                            .integer()
                            .not_null()
                            .default(24),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("raid_protection_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("reportsThreads"))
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
                    .table(Alias::new("raid_protection_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("reportsNotifyReporter"))
                            .string()
                            .not_null()
                            .default("VERDICT"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("raid_protection_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("reportsTrustedRoleId"))
                            .string()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("raid_protection_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("reportsModRoleId"))
                            .string()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("raid_protection_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("reportsAbuseAction"))
                            .string()
                            .not_null()
                            .default("OFF"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("raid_protection_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("reportsAbuseThreshold"))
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
                    .table(Alias::new("raid_protection_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("reportsAbuseWindowDays"))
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
                    .table(Alias::new("raid_protection_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("inviteAutoLimit"))
                            .integer()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("raid_protection_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("jailNicknameLock"))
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
                    .table(Alias::new("raid_protection_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("sanctionCleanupTypes"))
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
                    .table(Alias::new("raid_protection_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("sanctionCleanupMessages"))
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
                    .table(Alias::new("raid_protection_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("sanctionCleanupInvites"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(
            manager,
            "raid_protection_configs",
            "sanctionCleanupInvites",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "raid_protection_configs",
            "sanctionCleanupMessages",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "raid_protection_configs",
            "sanctionCleanupTypes",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "raid_protection_configs",
            "jailNicknameLock",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "raid_protection_configs",
            "inviteAutoLimit",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "raid_protection_configs",
            "reportsAbuseWindowDays",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "raid_protection_configs",
            "reportsAbuseThreshold",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "raid_protection_configs",
            "reportsAbuseAction",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "raid_protection_configs",
            "reportsModRoleId",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "raid_protection_configs",
            "reportsTrustedRoleId",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "raid_protection_configs",
            "reportsNotifyReporter",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "raid_protection_configs",
            "reportsThreads",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "raid_protection_configs",
            "reportsGroupingWindowH",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "raid_protection_configs",
            "reportsGrouping",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "raid_protection_configs",
            "captchaReminderLastDate",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "raid_protection_configs",
            "captchaReminderDays",
        )
        .await?;
        Ok(())
    }
}
