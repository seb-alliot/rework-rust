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
                    .table(Alias::new("tournament_team_members"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("teamId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("tournamentId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("tournament_team_members_teamId_fkey")
                    .from(Alias::new("tournament_team_members"), Alias::new("teamId"))
                    .to(Alias::new("tournament_teams"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tournament_team_members_tournamentId_userId_key")
                    .table(Alias::new("tournament_team_members"))
                    .col(Alias::new("tournamentId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tournament_team_members_teamId_createdAt_idx")
                    .table(Alias::new("tournament_team_members"))
                    .col(Alias::new("teamId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tournament_team_members_userId_idx")
                    .table(Alias::new("tournament_team_members"))
                    .col(Alias::new("userId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("tournament_team_members"))
                    .name("tournament_team_members_teamId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("tournament_team_members_tournamentId_userId_key").table(Alias::new("tournament_team_members")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("tournament_team_members_teamId_createdAt_idx").table(Alias::new("tournament_team_members")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("tournament_team_members_userId_idx").table(Alias::new("tournament_team_members")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("tournament_team_members"))
                .to_owned())
            .await?;
        Ok(())
}
}
