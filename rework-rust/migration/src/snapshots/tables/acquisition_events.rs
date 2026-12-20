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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().null())
                    .col(ColumnDef::new(Alias::new("actor_hash")).string().null())
                    .col(ColumnDef::new(Alias::new("visitor_id")).string().null())
                    .col(ColumnDef::new(Alias::new("source")).string().null())
                    .col(ColumnDef::new(Alias::new("campaign")).string().null())
                    .col(ColumnDef::new(Alias::new("content")).string().null())
                    .col(ColumnDef::new(Alias::new("metadata")).json().null())
                    .col(ColumnDef::new(Alias::new("occurred_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_acquisition_events_step_occurred_at")
                    .table(Alias::new("acquisition_events"))
                    .col(Alias::new("step"))
                    .col(Alias::new("occurred_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_acquisition_events_guild_id_occurred_at")
                    .table(Alias::new("acquisition_events"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("occurred_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_acquisition_events_visitor_id")
                    .table(Alias::new("acquisition_events"))
                    .col(Alias::new("visitor_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_acquisition_events_occurred_at")
                    .table(Alias::new("acquisition_events"))
                    .col(Alias::new("occurred_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("idx_acquisition_events_step_occurred_at").table(Alias::new("acquisition_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_acquisition_events_guild_id_occurred_at").table(Alias::new("acquisition_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_acquisition_events_visitor_id").table(Alias::new("acquisition_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_acquisition_events_occurred_at").table(Alias::new("acquisition_events")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("acquisition_events"))
                .to_owned())
            .await?;
        Ok(())
}
}
