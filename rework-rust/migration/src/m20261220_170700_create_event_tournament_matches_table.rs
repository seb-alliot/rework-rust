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
                    .table(Alias::new("event_tournament_matches"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("event_id")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("stage"))
                            .string()
                            .not_null()
                            .default("W"),
                    )
                    .col(ColumnDef::new(Alias::new("round")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("position")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("player1_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("player2_id")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("score1"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("score2"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("sets")).json().null())
                    .col(
                        ColumnDef::new(Alias::new("updated_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("event_tournament_matches_event_id_events_fkey")
                            .from(
                                Alias::new("event_tournament_matches"),
                                Alias::new("event_id"),
                            )
                            .to(Alias::new("events"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("event_tournament_matches_event_id_stage_round_position_uniq")
                    .table(Alias::new("event_tournament_matches"))
                    .col(Alias::new("event_id"))
                    .col(Alias::new("stage"))
                    .col(Alias::new("round"))
                    .col(Alias::new("position"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("event_tournament_matches"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
