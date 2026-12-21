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
                    .table(Alias::new("audit_events"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("eventType")).string().not_null())
                    .col(ColumnDef::new(Alias::new("targetType")).string().not_null())
                    .col(ColumnDef::new(Alias::new("targetId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("targetName")).string().null())
                    .col(ColumnDef::new(Alias::new("executorId")).string().null())
                    .col(ColumnDef::new(Alias::new("executorName")).string().null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(ColumnDef::new(Alias::new("channelName")).string().null())
                    .col(ColumnDef::new(Alias::new("before")).json().null())
                    .col(ColumnDef::new(Alias::new("after")).json().null())
                    .col(ColumnDef::new(Alias::new("changes")).json().not_null())
                    .col(ColumnDef::new(Alias::new("changedFields")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("reason")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("audit_events_guildId_fkey")
                    .from(Alias::new("audit_events"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("audit_events_guildId_createdAt_idx")
                    .table(Alias::new("audit_events"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("audit_events_guildId_eventType_createdAt_idx")
                    .table(Alias::new("audit_events"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("eventType"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("audit_events_guildId_executorId_createdAt_idx")
                    .table(Alias::new("audit_events"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("executorId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("audit_events_guildId_targetId_idx")
                    .table(Alias::new("audit_events"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("targetId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("audit_events_guildId_channelId_createdAt_idx")
                    .table(Alias::new("audit_events"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("channelId"))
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
                    .table(Alias::new("audit_events"))
                    .name("audit_events_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("audit_events_guildId_createdAt_idx").table(Alias::new("audit_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("audit_events_guildId_eventType_createdAt_idx").table(Alias::new("audit_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("audit_events_guildId_executorId_createdAt_idx").table(Alias::new("audit_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("audit_events_guildId_targetId_idx").table(Alias::new("audit_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("audit_events_guildId_channelId_createdAt_idx").table(Alias::new("audit_events")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("audit_events"))
                .to_owned())
            .await?;
        Ok(())
}
}
