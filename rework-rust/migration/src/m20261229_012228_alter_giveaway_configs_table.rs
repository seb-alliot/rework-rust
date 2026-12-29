// runique: from m20261221_172249_create_giveaway_configs_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("giveaway_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("blockedUserIds"))
                            .array(ColumnType::Text)
                            .not_null()
                            .default("{}"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("giveaway_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("showParticipantCount"))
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
                    .table(Alias::new("giveaway_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("showParticipantsButton"))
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
            "giveaway_configs",
            "showParticipantsButton",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "giveaway_configs",
            "showParticipantCount",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "giveaway_configs", "blockedUserIds")
            .await?;
        Ok(())
    }
}
