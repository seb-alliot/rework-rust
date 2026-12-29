// runique: from m20261221_172249_create_guilds_table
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
                    .add_column(ColumnDef::new(Alias::new("mcpTone")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(ColumnDef::new(Alias::new("onDutyRoleId")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("recruitmentAutoReject"))
                            .json()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("logFormat"))
                            .string()
                            .not_null()
                            .default("default"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("logCategoryChannels"))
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
                        ColumnDef::new(Alias::new("logAttachmentCopy"))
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
                        ColumnDef::new(Alias::new("logMessageCacheHours"))
                            .integer()
                            .not_null()
                            .default(2),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("ticketAutoAssignEnabled"))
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
                        ColumnDef::new(Alias::new("ticketInactivityCloseEnabled"))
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
                        ColumnDef::new(Alias::new("ticketInactivityCloseHours"))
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
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("ticketSupportHours"))
                            .json()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("ticketOutOfHoursMode"))
                            .string()
                            .not_null()
                            .default("NOTICE"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("ticketOutOfHoursMessage"))
                            .string()
                            .not_null()
                            .default(""),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("ticketAiEnabled"))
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
                        ColumnDef::new(Alias::new("ticketAiApiKeyEnc"))
                            .string()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("ticketAiAutoReplyEnabled"))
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
                        ColumnDef::new(Alias::new("ticketKbSuggestEnabled"))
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
                        ColumnDef::new(Alias::new("ticketApprovalsRequired"))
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
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("ticketSlaAlertsEnabled"))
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
                        ColumnDef::new(Alias::new("ticketSlaEscalatePriority"))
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
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("ticketTranscriptEnd"))
                            .string()
                            .not_null()
                            .default("DELETION"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("ticketTranscriptSkipClosed"))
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
                        ColumnDef::new(Alias::new("ticketTranscriptDmOpener"))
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
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("ticketTranscriptDmStaff"))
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
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("ticketPanelShowTypes"))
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
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("messageCacheEnabled"))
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
                        ColumnDef::new(Alias::new("honeypotNoticeTitle"))
                            .string()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("honeypotNoticeDesc"))
                            .string()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(manager, "guilds", "honeypotNoticeDesc")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "honeypotNoticeTitle")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "messageCacheEnabled")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "ticketPanelShowTypes")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "ticketTranscriptDmStaff")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "ticketTranscriptDmOpener")
            .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "guilds",
            "ticketTranscriptSkipClosed",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "ticketTranscriptEnd")
            .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "guilds",
            "ticketSlaEscalatePriority",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "ticketSlaAlertsEnabled")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "ticketApprovalsRequired")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "ticketKbSuggestEnabled")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "ticketAiAutoReplyEnabled")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "ticketAiApiKeyEnc")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "ticketAiEnabled").await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "ticketOutOfHoursMessage")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "ticketOutOfHoursMode")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "ticketSupportHours")
            .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "guilds",
            "ticketInactivityCloseHours",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "guilds",
            "ticketInactivityCloseEnabled",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "ticketAutoAssignEnabled")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "logMessageCacheHours")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "logAttachmentCopy")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "logCategoryChannels")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "logFormat").await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "recruitmentAutoReject")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "onDutyRoleId").await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "mcpTone").await?;
        Ok(())
    }
}
