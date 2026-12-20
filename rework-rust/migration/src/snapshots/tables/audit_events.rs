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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("event_type")).string().not_null())
                    .col(ColumnDef::new(Alias::new("target_type")).string().not_null())
                    .col(ColumnDef::new(Alias::new("target_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("target_name")).string().null())
                    .col(ColumnDef::new(Alias::new("executor_id")).string().null())
                    .col(ColumnDef::new(Alias::new("executor_name")).string().null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("channel_name")).string().null())
                    .col(ColumnDef::new(Alias::new("before")).json().null())
                    .col(ColumnDef::new(Alias::new("after")).json().null())
                    .col(ColumnDef::new(Alias::new("changes")).json().not_null())
                    .col(ColumnDef::new(Alias::new("changed_fields")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("reason")).string().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("audit_events_guild_id_guilds_fkey")
                    .from(Alias::new("audit_events"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_audit_events_guild_id_created_at")
                    .table(Alias::new("audit_events"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_audit_events_guild_id_event_type_created_at")
                    .table(Alias::new("audit_events"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("event_type"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_audit_events_guild_id_executor_id_created_at")
                    .table(Alias::new("audit_events"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("executor_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_audit_events_guild_id_target_id")
                    .table(Alias::new("audit_events"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("target_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_audit_events_guild_id_channel_id_created_at")
                    .table(Alias::new("audit_events"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("channel_id"))
                    .col(Alias::new("created_at"))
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
                    .name("audit_events_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_audit_events_guild_id_created_at").table(Alias::new("audit_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_audit_events_guild_id_event_type_created_at").table(Alias::new("audit_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_audit_events_guild_id_executor_id_created_at").table(Alias::new("audit_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_audit_events_guild_id_target_id").table(Alias::new("audit_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_audit_events_guild_id_channel_id_created_at").table(Alias::new("audit_events")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("audit_events"))
                .to_owned())
            .await?;
        Ok(())
}
}
