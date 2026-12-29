// runique: from m20261221_172249_create_scheduled_tasks_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("scheduled_tasks"))
                    .add_column(
                        ColumnDef::new(Alias::new("giveawayTemplateId"))
                            .string()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("scheduled_tasks"))
                    .add_column(
                        ColumnDef::new(Alias::new("xpBoostMultiplier"))
                            .double()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("scheduled_tasks"))
                    .add_column(ColumnDef::new(Alias::new("xpBoostHours")).integer().null())
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("scheduled_tasks_giveawayTemplateId_idx")
                    .table(Alias::new("scheduled_tasks"))
                    .col(Alias::new("giveawayTemplateId"))
                    .to_owned(),
            )
            .await?;

        runique_cli::migration::runtime::add_foreign_key(
            manager,
            "scheduled_tasks",
            ForeignKey::create()
                .name("scheduled_tasks_giveawayTemplateId_fkey")
                .from(
                    Alias::new("scheduled_tasks"),
                    Alias::new("giveawayTemplateId"),
                )
                .to(Alias::new("giveaway_templates"), Alias::new("id"))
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
            "scheduled_tasks",
            ForeignKey::create()
                .name("scheduled_tasks_giveawayTemplateId_fkey")
                .from(
                    Alias::new("scheduled_tasks"),
                    Alias::new("giveawayTemplateId"),
                )
                .to(Alias::new("giveaway_templates"), Alias::new("id"))
                .on_delete(ForeignKeyAction::SetNull)
                .on_update(ForeignKeyAction::Cascade)
                .to_owned(),
        )
        .await?;

        runique_cli::migration::runtime::drop_index(
            manager,
            "scheduled_tasks",
            "scheduled_tasks_giveawayTemplateId_idx",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "scheduled_tasks", "xpBoostHours")
            .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "scheduled_tasks",
            "xpBoostMultiplier",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "scheduled_tasks",
            "giveawayTemplateId",
        )
        .await?;
        Ok(())
    }
}
