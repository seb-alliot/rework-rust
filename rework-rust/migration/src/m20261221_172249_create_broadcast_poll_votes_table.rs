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
                    .table(Alias::new("broadcast_poll_votes"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("broadcastId"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("optionIndex"))
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updatedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .primary_key(
                        Index::create()
                            .col(Alias::new("broadcastId"))
                            .col(Alias::new("userId")),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("broadcast_poll_votes_broadcastId_fkey")
                            .from(
                                Alias::new("broadcast_poll_votes"),
                                Alias::new("broadcastId"),
                            )
                            .to(Alias::new("broadcast_logs"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("broadcast_poll_votes_broadcastId_optionIndex_idx")
                    .table(Alias::new("broadcast_poll_votes"))
                    .col(Alias::new("broadcastId"))
                    .col(Alias::new("optionIndex"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("broadcast_poll_votes"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
