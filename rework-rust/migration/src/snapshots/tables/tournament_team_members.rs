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
                    .col(ColumnDef::new(Alias::new("team_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("tournament_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("tournament_team_members_team_id_tournament_teams_fkey")
                    .from(Alias::new("tournament_team_members"), Alias::new("team_id"))
                    .to(Alias::new("tournament_teams"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tournament_team_members_tournament_id_user_id_uniq")
                    .table(Alias::new("tournament_team_members"))
                    .col(Alias::new("tournament_id"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tournament_team_members_team_id_created_at")
                    .table(Alias::new("tournament_team_members"))
                    .col(Alias::new("team_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tournament_team_members_user_id")
                    .table(Alias::new("tournament_team_members"))
                    .col(Alias::new("user_id"))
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
                    .name("tournament_team_members_team_id_tournament_teams_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("tournament_team_members_tournament_id_user_id_uniq").table(Alias::new("tournament_team_members")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tournament_team_members_team_id_created_at").table(Alias::new("tournament_team_members")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tournament_team_members_user_id").table(Alias::new("tournament_team_members")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("tournament_team_members"))
                .to_owned())
            .await?;
        Ok(())
}
}
