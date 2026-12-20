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
                    .table(Alias::new("staff_poll_votes"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("poll_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("option_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("staff_user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("weight")).double().not_null().default(1.0))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_poll_votes_poll_id_staff_polls_fkey")
                    .from(Alias::new("staff_poll_votes"), Alias::new("poll_id"))
                    .to(Alias::new("staff_polls"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_poll_votes_option_id_staff_poll_options_fkey")
                    .from(Alias::new("staff_poll_votes"), Alias::new("option_id"))
                    .to(Alias::new("staff_poll_options"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_poll_votes_staff_user_id_staff_members_fkey")
                    .from(Alias::new("staff_poll_votes"), Alias::new("staff_user_id"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_poll_votes_poll_id_staff_user_id_uniq")
                    .table(Alias::new("staff_poll_votes"))
                    .col(Alias::new("poll_id"))
                    .col(Alias::new("staff_user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_poll_votes_option_id")
                    .table(Alias::new("staff_poll_votes"))
                    .col(Alias::new("option_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_poll_votes_staff_user_id")
                    .table(Alias::new("staff_poll_votes"))
                    .col(Alias::new("staff_user_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_poll_votes"))
                    .name("staff_poll_votes_poll_id_staff_polls_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_poll_votes"))
                    .name("staff_poll_votes_option_id_staff_poll_options_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_poll_votes"))
                    .name("staff_poll_votes_staff_user_id_staff_members_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_poll_votes_poll_id_staff_user_id_uniq").table(Alias::new("staff_poll_votes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_poll_votes_option_id").table(Alias::new("staff_poll_votes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_poll_votes_staff_user_id").table(Alias::new("staff_poll_votes")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_poll_votes"))
                .to_owned())
            .await?;
        Ok(())
}
}
