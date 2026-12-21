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
                    .table(Alias::new("simulation_answers"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("sessionId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("stepIndex")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("stepId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("stepKind")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("expectedAction"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("expectedMinutes"))
                            .integer()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("chosenAction")).string().null())
                    .col(ColumnDef::new(Alias::new("chosenMinutes")).integer().null())
                    .col(
                        ColumnDef::new(Alias::new("correct"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("partiallyCorrect"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("points"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("maxPoints"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("slow"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("reason"))
                            .string()
                            .not_null()
                            .default(""),
                    )
                    .col(
                        ColumnDef::new(Alias::new("responseMs"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("postedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(ColumnDef::new(Alias::new("answeredAt")).date_time().null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("simulation_answers_sessionId_fkey")
                            .from(Alias::new("simulation_answers"), Alias::new("sessionId"))
                            .to(Alias::new("simulation_sessions"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("simulation_answers_sessionId_stepIndex_key")
                    .table(Alias::new("simulation_answers"))
                    .col(Alias::new("sessionId"))
                    .col(Alias::new("stepIndex"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("simulation_answers_sessionId_stepIndex_idx")
                    .table(Alias::new("simulation_answers"))
                    .col(Alias::new("sessionId"))
                    .col(Alias::new("stepIndex"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("simulation_answers"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
