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
                    .table(Alias::new("tournament_teams"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("tournament_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("entrant_id")).string().null().unique_key())
                    .col(ColumnDef::new(Alias::new("waiter_id")).string().null().unique_key())
                    .col(ColumnDef::new(Alias::new("code")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("tournament_teams_tournament_id_tournaments_fkey")
                    .from(Alias::new("tournament_teams"), Alias::new("tournament_id"))
                    .to(Alias::new("tournaments"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("tournament_teams_entrant_id_tournament_entrants_fkey")
                    .from(Alias::new("tournament_teams"), Alias::new("entrant_id"))
                    .to(Alias::new("tournament_entrants"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("tournament_teams_waiter_id_tournament_waiters_fkey")
                    .from(Alias::new("tournament_teams"), Alias::new("waiter_id"))
                    .to(Alias::new("tournament_waiters"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tournament_teams_tournament_id_code_uniq")
                    .table(Alias::new("tournament_teams"))
                    .col(Alias::new("tournament_id"))
                    .col(Alias::new("code"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("tournament_teams"))
                    .name("tournament_teams_tournament_id_tournaments_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("tournament_teams"))
                    .name("tournament_teams_entrant_id_tournament_entrants_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("tournament_teams"))
                    .name("tournament_teams_waiter_id_tournament_waiters_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("tournament_teams_tournament_id_code_uniq").table(Alias::new("tournament_teams")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("tournament_teams"))
                .to_owned())
            .await?;
        Ok(())
}
}
