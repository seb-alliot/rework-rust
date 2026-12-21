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
                    .table(Alias::new("broadcast_deliveries"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("broadcastId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(ColumnDef::new(Alias::new("channelName")).string().null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null())
                    .col(ColumnDef::new(Alias::new("reason")).string().null())
                    .col(ColumnDef::new(Alias::new("messageId")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("broadcast_deliveries_broadcastId_fkey")
                    .from(Alias::new("broadcast_deliveries"), Alias::new("broadcastId"))
                    .to(Alias::new("broadcast_logs"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("broadcast_deliveries_broadcastId_idx")
                    .table(Alias::new("broadcast_deliveries"))
                    .col(Alias::new("broadcastId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("broadcast_deliveries_guildId_idx")
                    .table(Alias::new("broadcast_deliveries"))
                    .col(Alias::new("guildId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("broadcast_deliveries_status_idx")
                    .table(Alias::new("broadcast_deliveries"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("broadcast_deliveries"))
                    .name("broadcast_deliveries_broadcastId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("broadcast_deliveries_broadcastId_idx").table(Alias::new("broadcast_deliveries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("broadcast_deliveries_guildId_idx").table(Alias::new("broadcast_deliveries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("broadcast_deliveries_status_idx").table(Alias::new("broadcast_deliveries")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("broadcast_deliveries"))
                .to_owned())
            .await?;
        Ok(())
}
}
