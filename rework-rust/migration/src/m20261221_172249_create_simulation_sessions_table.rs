// runique: from none
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("simulation_sessions"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("scenarioId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("traineeId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("traineeName"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("status"))
                            .string()
                            .not_null()
                            .default("RUNNING"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("currentStep"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("webhookId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("postedMessageIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("score"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("maxScore"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("scorePercent"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("correctCount"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("partialCount"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("missedCount"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("averageResponseMs"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("advice"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("startedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(ColumnDef::new(Alias::new("completedAt")).date_time().null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("simulation_sessions_scenarioId_fkey")
                            .from(Alias::new("simulation_sessions"), Alias::new("scenarioId"))
                            .to(Alias::new("simulation_scenarios"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("simulation_sessions_guildId_fkey")
                            .from(Alias::new("simulation_sessions"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("simulation_sessions_guildId_startedAt_idx")
                    .table(Alias::new("simulation_sessions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("startedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("simulation_sessions_guildId_traineeId_startedAt_idx")
                    .table(Alias::new("simulation_sessions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("traineeId"))
                    .col(Alias::new("startedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("simulation_sessions_guildId_status_idx")
                    .table(Alias::new("simulation_sessions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_simulation_sessions_scenarioId")
                    .table(Alias::new("simulation_sessions"))
                    .col(Alias::new("scenarioId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("simulation_sessions"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
