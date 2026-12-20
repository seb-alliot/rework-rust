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
                    .table(Alias::new("tickets"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().null().unique_key())
                    .col(ColumnDef::new(Alias::new("mode")).string().not_null().default("CHANNEL"))
                    .col(ColumnDef::new(Alias::new("thread_id")).string().null().unique_key())
                    .col(ColumnDef::new(Alias::new("ticket_type_id")).string().null())
                    .col(ColumnDef::new(Alias::new("ticket_type_label")).string().null())
                    .col(ColumnDef::new(Alias::new("staff_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("category_id")).string().null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("username")).string().not_null())
                    .col(ColumnDef::new(Alias::new("reason")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().not_null())
                    .col(ColumnDef::new_with_type(Alias::new("status"), if manager.get_connection().get_database_backend() == sea_orm::DbBackend::Postgres { ColumnType::Enum { name: Alias::new("TicketStatus").into_iden(), variants: vec![Alias::new("PENDING").into_iden(), Alias::new("OPEN").into_iden(), Alias::new("CLAIMED").into_iden(), Alias::new("CLOSED").into_iden(), Alias::new("ARCHIVED").into_iden(), Alias::new("REJECTED").into_iden(), Alias::new("ORPHANED").into_iden(), Alias::new("QUEUED").into_iden()] } } else { ColumnType::String(Default::default()) }).not_null().default("OPEN"))
                    .col(ColumnDef::new(Alias::new("claimed_by_id")).string().null())
                    .col(ColumnDef::new(Alias::new("claimed_by_name")).string().null())
                    .col(ColumnDef::new(Alias::new("closed_by_id")).string().null())
                    .col(ColumnDef::new(Alias::new("closed_by_name")).string().null())
                    .col(ColumnDef::new(Alias::new("transcript_id")).string().null())
                    .col(ColumnDef::new(Alias::new("restore_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("last_restored_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("closed_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("first_response_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("first_responder_id")).string().null())
                    .col(ColumnDef::new(Alias::new("last_member_message_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("last_staff_message_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("priority")).string().not_null().default("NORMAL"))
                    .col(ColumnDef::new(Alias::new("tags")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("inactivity_alert_sent")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("staff_reminder_sent_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("staff_reminder_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("is_anonymous")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("staff_server_guild_id")).string().null())
                    .col(ColumnDef::new(Alias::new("lock_until_claim")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("review_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("review_message_id")).string().null())
                    .col(ColumnDef::new(Alias::new("reviewed_by_id")).string().null())
                    .col(ColumnDef::new(Alias::new("reviewed_by_name")).string().null())
                    .col(ColumnDef::new(Alias::new("reviewed_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("rejection_reason")).string().null())
                    .col(ColumnDef::new(Alias::new("queued_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("queue_scope")).string().null())
                    .col(ColumnDef::new(Alias::new("archived_by_id")).string().null())
                    .col(ColumnDef::new(Alias::new("archived_by_name")).string().null())
                    .col(ColumnDef::new(Alias::new("archived_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("archived_from_category_id")).string().null())
                    .col(ColumnDef::new(Alias::new("deletion_locked")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("deletion_locked_until")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("deletion_locked_by_id")).string().null())
                    .col(ColumnDef::new(Alias::new("deletion_locked_by_name")).string().null())
                    .col(ColumnDef::new(Alias::new("deletion_lock_reason")).string().null())
                    .col(ColumnDef::new(Alias::new("mood_label")).string().null())
                    .col(ColumnDef::new(Alias::new("mood_score")).double().null())
                    .col(ColumnDef::new(Alias::new("peak_toxicity")).double().null())
                    .col(ColumnDef::new(Alias::new("mood_updated_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("source")).string().not_null().default("DISCORD"))
                    .col(ColumnDef::new(Alias::new("requester_email")).string().null())
                    .col(ColumnDef::new(Alias::new("web_access_token")).string().null().unique_key())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("tickets_guild_id_guilds_fkey")
                    .from(Alias::new("tickets"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tickets_guild_id_created_at")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tickets_guild_id_status_created_at")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("status"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tickets_guild_id_user_id_status")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tickets_guild_id_status_inactivity_alert_sent")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("status"))
                    .col(Alias::new("inactivity_alert_sent"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tickets_guild_id_transcript_id")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("transcript_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tickets_guild_id_closed_at")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("closed_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tickets_guild_id_claimed_by_id_status")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("claimed_by_id"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tickets_status_queued_at")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("status"))
                    .col(Alias::new("queued_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("tickets"))
                    .name("tickets_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tickets_guild_id_created_at").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tickets_guild_id_status_created_at").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tickets_guild_id_user_id_status").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tickets_guild_id_status_inactivity_alert_sent").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tickets_guild_id_transcript_id").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tickets_guild_id_closed_at").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tickets_guild_id_claimed_by_id_status").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tickets_status_queued_at").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("tickets"))
                .to_owned())
            .await?;
        Ok(())
}
}
