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
                    .col(ColumnDef::new(Alias::new("broadcast_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("channel_name")).string().null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null())
                    .col(ColumnDef::new(Alias::new("reason")).string().null())
                    .col(ColumnDef::new(Alias::new("message_id")).string().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("broadcast_deliveries_broadcast_id_broadcast_logs_fkey")
                    .from(Alias::new("broadcast_deliveries"), Alias::new("broadcast_id"))
                    .to(Alias::new("broadcast_logs"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_broadcast_deliveries_broadcast_id")
                    .table(Alias::new("broadcast_deliveries"))
                    .col(Alias::new("broadcast_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_broadcast_deliveries_guild_id")
                    .table(Alias::new("broadcast_deliveries"))
                    .col(Alias::new("guild_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_broadcast_deliveries_status")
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
                    .name("broadcast_deliveries_broadcast_id_broadcast_logs_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_broadcast_deliveries_broadcast_id").table(Alias::new("broadcast_deliveries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_broadcast_deliveries_guild_id").table(Alias::new("broadcast_deliveries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_broadcast_deliveries_status").table(Alias::new("broadcast_deliveries")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("broadcast_deliveries"))
                .to_owned())
            .await?;
        Ok(())
}
}
