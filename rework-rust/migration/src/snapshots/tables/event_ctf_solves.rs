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
                    .table(Alias::new("event_ctf_solves"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("challengeId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("participantId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("solvedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("event_ctf_solves_challengeId_fkey")
                    .from(Alias::new("event_ctf_solves"), Alias::new("challengeId"))
                    .to(Alias::new("event_ctf_challenges"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("event_ctf_solves_participantId_fkey")
                    .from(Alias::new("event_ctf_solves"), Alias::new("participantId"))
                    .to(Alias::new("event_participants"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("event_ctf_solves_challengeId_participantId_key")
                    .table(Alias::new("event_ctf_solves"))
                    .col(Alias::new("challengeId"))
                    .col(Alias::new("participantId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_event_ctf_solves_participantId")
                    .table(Alias::new("event_ctf_solves"))
                    .col(Alias::new("participantId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("event_ctf_solves"))
                    .name("event_ctf_solves_challengeId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("event_ctf_solves"))
                    .name("event_ctf_solves_participantId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("event_ctf_solves_challengeId_participantId_key").table(Alias::new("event_ctf_solves")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_event_ctf_solves_participantId").table(Alias::new("event_ctf_solves")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("event_ctf_solves"))
                .to_owned())
            .await?;
        Ok(())
}
}
