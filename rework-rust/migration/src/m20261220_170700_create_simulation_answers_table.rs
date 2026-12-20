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
                    .col(ColumnDef::new(Alias::new("session_id")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("step_index"))
                            .integer()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("step_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("step_kind")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("expected_action"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("expected_minutes"))
                            .integer()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("chosen_action")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("chosen_minutes"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("correct"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("partially_correct"))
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
                        ColumnDef::new(Alias::new("max_points"))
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
                        ColumnDef::new(Alias::new("response_ms"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("posted_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("answered_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("simulation_answers_session_id_simulation_sessions_fkey")
                            .from(Alias::new("simulation_answers"), Alias::new("session_id"))
                            .to(Alias::new("simulation_sessions"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("simulation_answers_session_id_step_index_uniq")
                    .table(Alias::new("simulation_answers"))
                    .col(Alias::new("session_id"))
                    .col(Alias::new("step_index"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_simulation_answers_session_id_step_index")
                    .table(Alias::new("simulation_answers"))
                    .col(Alias::new("session_id"))
                    .col(Alias::new("step_index"))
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
