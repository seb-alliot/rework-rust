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
                    .table(Alias::new("analytics_alert_events"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("ruleId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("periodKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("value")).double().not_null())
                    .col(ColumnDef::new(Alias::new("baseline")).double().null())
                    .col(ColumnDef::new(Alias::new("delivered")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("triggeredAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("analytics_alert_events_ruleId_fkey")
                    .from(Alias::new("analytics_alert_events"), Alias::new("ruleId"))
                    .to(Alias::new("analytics_alert_rules"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("analytics_alert_events_guildId_triggeredAt_idx")
                    .table(Alias::new("analytics_alert_events"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("triggeredAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("analytics_alert_events_ruleId_triggeredAt_idx")
                    .table(Alias::new("analytics_alert_events"))
                    .col(Alias::new("ruleId"))
                    .col(Alias::new("triggeredAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("analytics_alert_events"))
                    .name("analytics_alert_events_ruleId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("analytics_alert_events_guildId_triggeredAt_idx").table(Alias::new("analytics_alert_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("analytics_alert_events_ruleId_triggeredAt_idx").table(Alias::new("analytics_alert_events")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("analytics_alert_events"))
                .to_owned())
            .await?;
        Ok(())
}
}
