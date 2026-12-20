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
                    .table(Alias::new("tournament_votes"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("tournament_id"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("phase")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("stage")).string().not_null())
                    .col(ColumnDef::new(Alias::new("round")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("position")).integer().not_null())
                    .col(
                        ColumnDef::new(Alias::new("entrant_ids"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(ColumnDef::new(Alias::new("channel_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("message_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("ends_at"))
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("tournament_votes_tournament_id_tournaments_fkey")
                            .from(Alias::new("tournament_votes"), Alias::new("tournament_id"))
                            .to(Alias::new("tournaments"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tournament_votes_tournament_id_phase_stage_round_position_uniq")
                    .table(Alias::new("tournament_votes"))
                    .col(Alias::new("tournament_id"))
                    .col(Alias::new("phase"))
                    .col(Alias::new("stage"))
                    .col(Alias::new("round"))
                    .col(Alias::new("position"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tournament_votes_ends_at")
                    .table(Alias::new("tournament_votes"))
                    .col(Alias::new("ends_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("tournament_votes"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
