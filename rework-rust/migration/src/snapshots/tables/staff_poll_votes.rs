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
                    .col(ColumnDef::new(Alias::new("pollId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("optionId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("staffUserId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("weight")).double().not_null().default(1.0))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_poll_votes_pollId_fkey")
                    .from(Alias::new("staff_poll_votes"), Alias::new("pollId"))
                    .to(Alias::new("staff_polls"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_poll_votes_optionId_fkey")
                    .from(Alias::new("staff_poll_votes"), Alias::new("optionId"))
                    .to(Alias::new("staff_poll_options"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_poll_votes_staffUserId_fkey")
                    .from(Alias::new("staff_poll_votes"), Alias::new("staffUserId"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_poll_votes_pollId_staffUserId_key")
                    .table(Alias::new("staff_poll_votes"))
                    .col(Alias::new("pollId"))
                    .col(Alias::new("staffUserId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_poll_votes_optionId")
                    .table(Alias::new("staff_poll_votes"))
                    .col(Alias::new("optionId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_poll_votes_staffUserId")
                    .table(Alias::new("staff_poll_votes"))
                    .col(Alias::new("staffUserId"))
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
                    .name("staff_poll_votes_pollId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_poll_votes"))
                    .name("staff_poll_votes_optionId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_poll_votes"))
                    .name("staff_poll_votes_staffUserId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_poll_votes_pollId_staffUserId_key").table(Alias::new("staff_poll_votes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_poll_votes_optionId").table(Alias::new("staff_poll_votes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_poll_votes_staffUserId").table(Alias::new("staff_poll_votes")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_poll_votes"))
                .to_owned())
            .await?;
        Ok(())
}
}
