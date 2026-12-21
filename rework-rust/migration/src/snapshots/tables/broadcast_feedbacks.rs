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
                    .table(Alias::new("broadcast_feedbacks"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("broadcastId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("content")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("broadcast_feedbacks_broadcastId_fkey")
                    .from(Alias::new("broadcast_feedbacks"), Alias::new("broadcastId"))
                    .to(Alias::new("broadcast_logs"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("broadcast_feedbacks_broadcastId_createdAt_idx")
                    .table(Alias::new("broadcast_feedbacks"))
                    .col(Alias::new("broadcastId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("broadcast_feedbacks"))
                    .name("broadcast_feedbacks_broadcastId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("broadcast_feedbacks_broadcastId_createdAt_idx").table(Alias::new("broadcast_feedbacks")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("broadcast_feedbacks"))
                .to_owned())
            .await?;
        Ok(())
}
}
