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
                    .table(Alias::new("custom_event_registrations"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("event_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("username")).string().null())
                    .col(ColumnDef::new(Alias::new("user_tag")).string().null())
                    .col(ColumnDef::new(Alias::new("form_data")).json().null())
                    .col(ColumnDef::new(Alias::new("seed")).integer().null())
                    .col(ColumnDef::new(Alias::new("team_name")).string().null())
                    .col(ColumnDef::new(Alias::new("team_member_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("custom_event_registrations_event_id_events_fkey")
                    .from(Alias::new("custom_event_registrations"), Alias::new("event_id"))
                    .to(Alias::new("events"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("custom_event_registrations_event_id_user_id_uniq")
                    .table(Alias::new("custom_event_registrations"))
                    .col(Alias::new("event_id"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_custom_event_registrations_event_id")
                    .table(Alias::new("custom_event_registrations"))
                    .col(Alias::new("event_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_custom_event_registrations_guild_id_user_id")
                    .table(Alias::new("custom_event_registrations"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("custom_event_registrations"))
                    .name("custom_event_registrations_event_id_events_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("custom_event_registrations_event_id_user_id_uniq").table(Alias::new("custom_event_registrations")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_custom_event_registrations_event_id").table(Alias::new("custom_event_registrations")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_custom_event_registrations_guild_id_user_id").table(Alias::new("custom_event_registrations")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("custom_event_registrations"))
                .to_owned())
            .await?;
        Ok(())
}
}
