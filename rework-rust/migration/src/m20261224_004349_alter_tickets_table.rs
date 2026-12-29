// runique: from m20261221_172249_create_tickets_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(ColumnDef::new(Alias::new("originGuildId")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(
                        ColumnDef::new(Alias::new("closedSpans"))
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
                    .table(Alias::new("tickets"))
                    .add_column(
                        ColumnDef::new(Alias::new("inactivityAlertAt"))
                            .date_time()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(
                        ColumnDef::new(Alias::new("aiAutoReplyAt"))
                            .date_time()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(
                        ColumnDef::new(Alias::new("githubIssueNumber"))
                            .integer()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(ColumnDef::new(Alias::new("githubIssueUrl")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(ColumnDef::new(Alias::new("slaWarnedAt")).date_time().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(
                        ColumnDef::new(Alias::new("slaBreachedAt"))
                            .date_time()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(
                        ColumnDef::new(Alias::new("approvedBy"))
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
                    .table(Alias::new("tickets"))
                    .add_column(
                        ColumnDef::new(Alias::new("paused"))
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
                    .table(Alias::new("tickets"))
                    .add_column(ColumnDef::new(Alias::new("pausedUntil")).date_time().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(ColumnDef::new(Alias::new("pausedById")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(
                        ColumnDef::new(Alias::new("closeRequestedAt"))
                            .date_time()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(
                        ColumnDef::new(Alias::new("closeRequestedById"))
                            .string()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(
                        ColumnDef::new(Alias::new("closeRequestReason"))
                            .string()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(
                        ColumnDef::new(Alias::new("closeRequestAutoHours"))
                            .integer()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(
                        ColumnDef::new(Alias::new("closeRequestMessageId"))
                            .string()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(ColumnDef::new(Alias::new("staffNote")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(ColumnDef::new(Alias::new("staffNoteById")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("tickets"))
                    .add_column(ColumnDef::new(Alias::new("staffNoteAt")).date_time().null())
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tickets_closeRequestedAt_idx")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("closeRequestedAt"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "tickets",
            "tickets_closeRequestedAt_idx",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "staffNoteAt").await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "staffNoteById").await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "staffNote").await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "closeRequestMessageId")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "closeRequestAutoHours")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "closeRequestReason")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "closeRequestedById")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "closeRequestedAt")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "pausedById").await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "pausedUntil").await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "paused").await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "approvedBy").await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "slaBreachedAt").await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "slaWarnedAt").await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "githubIssueUrl").await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "githubIssueNumber")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "aiAutoReplyAt").await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "inactivityAlertAt")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "closedSpans").await?;

        runique_cli::migration::runtime::drop_column(manager, "tickets", "originGuildId").await?;
        Ok(())
    }
}
