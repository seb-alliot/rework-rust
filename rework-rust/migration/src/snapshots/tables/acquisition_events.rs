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
                    .table(Alias::new("acquisition_events"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("step")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().null())
                    .col(ColumnDef::new(Alias::new("actorHash")).string().null())
                    .col(ColumnDef::new(Alias::new("visitorId")).string().null())
                    .col(ColumnDef::new(Alias::new("source")).string().null())
                    .col(ColumnDef::new(Alias::new("campaign")).string().null())
                    .col(ColumnDef::new(Alias::new("content")).string().null())
                    .col(ColumnDef::new(Alias::new("metadata")).json().null())
                    .col(ColumnDef::new(Alias::new("occurredAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("acquisition_events_step_occurredAt_idx")
                    .table(Alias::new("acquisition_events"))
                    .col(Alias::new("step"))
                    .col(Alias::new("occurredAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("acquisition_events_guildId_occurredAt_idx")
                    .table(Alias::new("acquisition_events"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("occurredAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("acquisition_events_visitorId_idx")
                    .table(Alias::new("acquisition_events"))
                    .col(Alias::new("visitorId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("acquisition_events_occurredAt_idx")
                    .table(Alias::new("acquisition_events"))
                    .col(Alias::new("occurredAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("acquisition_events_step_occurredAt_idx").table(Alias::new("acquisition_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("acquisition_events_guildId_occurredAt_idx").table(Alias::new("acquisition_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("acquisition_events_visitorId_idx").table(Alias::new("acquisition_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("acquisition_events_occurredAt_idx").table(Alias::new("acquisition_events")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("acquisition_events"))
                .to_owned())
            .await?;
        Ok(())
}
}
