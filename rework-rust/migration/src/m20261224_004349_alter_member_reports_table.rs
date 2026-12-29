// runique: from m20261221_172249_create_member_reports_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("member_reports"))
                    .add_column(
                        ColumnDef::new(Alias::new("category"))
                            .string()
                            .not_null()
                            .default("OTHER"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("member_reports"))
                    .add_column(
                        ColumnDef::new(Alias::new("urgent"))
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
                    .table(Alias::new("member_reports"))
                    .add_column(ColumnDef::new(Alias::new("incidentId")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_reports_guildId_reporterId_status_handledAt_idx")
                    .table(Alias::new("member_reports"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("reporterId"))
                    .col(Alias::new("status"))
                    .col(Alias::new("handledAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_reports_incidentId_idx")
                    .table(Alias::new("member_reports"))
                    .col(Alias::new("incidentId"))
                    .to_owned(),
            )
            .await?;

        runique_cli::migration::runtime::add_foreign_key(
            manager,
            "member_reports",
            ForeignKey::create()
                .name("member_reports_incidentId_fkey")
                .from(Alias::new("member_reports"), Alias::new("incidentId"))
                .to(Alias::new("report_incidents"), Alias::new("id"))
                .on_delete(ForeignKeyAction::SetNull)
                .on_update(ForeignKeyAction::Cascade)
                .to_owned(),
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::remove_foreign_key(
            manager,
            "member_reports",
            ForeignKey::create()
                .name("member_reports_incidentId_fkey")
                .from(Alias::new("member_reports"), Alias::new("incidentId"))
                .to(Alias::new("report_incidents"), Alias::new("id"))
                .on_delete(ForeignKeyAction::SetNull)
                .on_update(ForeignKeyAction::Cascade)
                .to_owned(),
        )
        .await?;

        runique_cli::migration::runtime::drop_index(
            manager,
            "member_reports",
            "member_reports_incidentId_idx",
        )
        .await?;

        runique_cli::migration::runtime::drop_index(
            manager,
            "member_reports",
            "member_reports_guildId_reporterId_status_handledAt_idx",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "member_reports", "incidentId")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "member_reports", "urgent").await?;

        runique_cli::migration::runtime::drop_column(manager, "member_reports", "category").await?;
        Ok(())
    }
}
