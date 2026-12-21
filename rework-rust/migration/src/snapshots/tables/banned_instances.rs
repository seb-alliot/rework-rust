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
                    .table(Alias::new("banned_instances"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("botClientId")).string().null())
                    .col(ColumnDef::new(Alias::new("machineFingerprint")).string().null())
                    .col(ColumnDef::new(Alias::new("reason")).string().null())
                    .col(ColumnDef::new(Alias::new("mode")).string().not_null())
                    .col(ColumnDef::new(Alias::new("bannedBy")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("unbannedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("unbannedBy")).string().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("banned_instances_botClientId_idx")
                    .table(Alias::new("banned_instances"))
                    .col(Alias::new("botClientId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("banned_instances_machineFingerprint_idx")
                    .table(Alias::new("banned_instances"))
                    .col(Alias::new("machineFingerprint"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("banned_instances_unbannedAt_idx")
                    .table(Alias::new("banned_instances"))
                    .col(Alias::new("unbannedAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("banned_instances_botClientId_idx").table(Alias::new("banned_instances")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("banned_instances_machineFingerprint_idx").table(Alias::new("banned_instances")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("banned_instances_unbannedAt_idx").table(Alias::new("banned_instances")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("banned_instances"))
                .to_owned())
            .await?;
        Ok(())
}
}
