// runique: column lengths recorded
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
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("tournamentId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("phase")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("stage")).string().not_null())
                    .col(ColumnDef::new(Alias::new("round")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("position")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("entrantIds")).array(ColumnType::Text).null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("messageId")).string().null())
                    .col(ColumnDef::new(Alias::new("endsAt")).date_time().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("tournament_votes_tournamentId_fkey")
                    .from(Alias::new("tournament_votes"), Alias::new("tournamentId"))
                    .to(Alias::new("tournaments"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tournament_votes_tournamentId_phase_stage_round_position_key")
                    .table(Alias::new("tournament_votes"))
                    .col(Alias::new("tournamentId"))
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
                    .name("tournament_votes_endsAt_idx")
                    .table(Alias::new("tournament_votes"))
                    .col(Alias::new("endsAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("tournament_votes"))
                    .name("tournament_votes_tournamentId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("tournament_votes_tournamentId_phase_stage_round_position_key").table(Alias::new("tournament_votes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("tournament_votes_endsAt_idx").table(Alias::new("tournament_votes")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("tournament_votes"))
                .to_owned())
            .await?;
        Ok(())
}
}
