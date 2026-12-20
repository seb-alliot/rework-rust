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
                    .col(ColumnDef::new(Alias::new("challenge_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("participant_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("solved_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("event_ctf_solves_challenge_id_event_ctf_challenges_fkey")
                    .from(Alias::new("event_ctf_solves"), Alias::new("challenge_id"))
                    .to(Alias::new("event_ctf_challenges"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("event_ctf_solves_participant_id_event_participants_fkey")
                    .from(Alias::new("event_ctf_solves"), Alias::new("participant_id"))
                    .to(Alias::new("event_participants"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("event_ctf_solves_challenge_id_participant_id_uniq")
                    .table(Alias::new("event_ctf_solves"))
                    .col(Alias::new("challenge_id"))
                    .col(Alias::new("participant_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_event_ctf_solves_participant_id")
                    .table(Alias::new("event_ctf_solves"))
                    .col(Alias::new("participant_id"))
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
                    .name("event_ctf_solves_challenge_id_event_ctf_challenges_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("event_ctf_solves"))
                    .name("event_ctf_solves_participant_id_event_participants_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("event_ctf_solves_challenge_id_participant_id_uniq").table(Alias::new("event_ctf_solves")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_event_ctf_solves_participant_id").table(Alias::new("event_ctf_solves")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("event_ctf_solves"))
                .to_owned())
            .await?;
        Ok(())
}
}
