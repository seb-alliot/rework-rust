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
                    .table(Alias::new("date_poll_votes"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("pollId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("date_poll_votes_pollId_fkey")
                            .from(Alias::new("date_poll_votes"), Alias::new("pollId"))
                            .to(Alias::new("date_polls"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("date_poll_votes_pollId_userId_key")
                    .table(Alias::new("date_poll_votes"))
                    .col(Alias::new("pollId"))
                    .col(Alias::new("userId"))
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
                    .table(Alias::new("date_poll_votes"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
