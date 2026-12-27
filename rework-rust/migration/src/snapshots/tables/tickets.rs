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
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("originGuildId")).string().null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().null().unique_key())
                    .col(ColumnDef::new(Alias::new("mode")).string().not_null().default("CHANNEL"))
                    .col(ColumnDef::new(Alias::new("threadId")).string().null().unique_key())
                    .col(ColumnDef::new(Alias::new("ticketTypeId")).string().null())
                    .col(ColumnDef::new(Alias::new("ticketTypeLabel")).string().null())
                    .col(ColumnDef::new(Alias::new("staffRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("categoryId")).string().null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("username")).string().not_null())
                    .col(ColumnDef::new(Alias::new("reason")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().not_null())
                    .col(ColumnDef::new_with_type(Alias::new("status"), if manager.get_connection().get_database_backend() == sea_orm::DbBackend::Postgres { ColumnType::Enum { name: Alias::new("\"TicketStatus\"").into_iden(), variants: vec![Alias::new("PENDING").into_iden(), Alias::new("OPEN").into_iden(), Alias::new("CLAIMED").into_iden(), Alias::new("CLOSED").into_iden(), Alias::new("ARCHIVED").into_iden(), Alias::new("REJECTED").into_iden(), Alias::new("ORPHANED").into_iden(), Alias::new("QUEUED").into_iden()] } } else { ColumnType::String(Default::default()) }).not_null().default("OPEN"))
                    .col(ColumnDef::new(Alias::new("claimedById")).string().null())
                    .col(ColumnDef::new(Alias::new("claimedByName")).string().null())
                    .col(ColumnDef::new(Alias::new("closedById")).string().null())
                    .col(ColumnDef::new(Alias::new("closedByName")).string().null())
                    .col(ColumnDef::new(Alias::new("transcriptId")).string().null())
                    .col(ColumnDef::new(Alias::new("restoreCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("lastRestoredAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("closedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("closedSpans")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("firstResponseAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("firstResponderId")).string().null())
                    .col(ColumnDef::new(Alias::new("lastMemberMessageAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("lastStaffMessageAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("priority")).string().not_null().default("NORMAL"))
                    .col(ColumnDef::new(Alias::new("tags")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("inactivityAlertSent")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("inactivityAlertAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("aiAutoReplyAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("githubIssueNumber")).integer().null())
                    .col(ColumnDef::new(Alias::new("githubIssueUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("staffReminderSentAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("staffReminderCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("slaWarnedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("slaBreachedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("isAnonymous")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("staffServerGuildId")).string().null())
                    .col(ColumnDef::new(Alias::new("lockUntilClaim")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("reviewChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("reviewMessageId")).string().null())
                    .col(ColumnDef::new(Alias::new("reviewedById")).string().null())
                    .col(ColumnDef::new(Alias::new("reviewedByName")).string().null())
                    .col(ColumnDef::new(Alias::new("reviewedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("approvedBy")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("rejectionReason")).string().null())
                    .col(ColumnDef::new(Alias::new("queuedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("queueScope")).string().null())
                    .col(ColumnDef::new(Alias::new("archivedById")).string().null())
                    .col(ColumnDef::new(Alias::new("archivedByName")).string().null())
                    .col(ColumnDef::new(Alias::new("archivedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("archivedFromCategoryId")).string().null())
                    .col(ColumnDef::new(Alias::new("deletionLocked")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("deletionLockedUntil")).date_time().null())
                    .col(ColumnDef::new(Alias::new("deletionLockedById")).string().null())
                    .col(ColumnDef::new(Alias::new("deletionLockedByName")).string().null())
                    .col(ColumnDef::new(Alias::new("deletionLockReason")).string().null())
                    .col(ColumnDef::new(Alias::new("paused")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("pausedUntil")).date_time().null())
                    .col(ColumnDef::new(Alias::new("pausedById")).string().null())
                    .col(ColumnDef::new(Alias::new("closeRequestedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("closeRequestedById")).string().null())
                    .col(ColumnDef::new(Alias::new("closeRequestReason")).string().null())
                    .col(ColumnDef::new(Alias::new("closeRequestAutoHours")).integer().null())
                    .col(ColumnDef::new(Alias::new("closeRequestMessageId")).string().null())
                    .col(ColumnDef::new(Alias::new("staffNote")).string().null())
                    .col(ColumnDef::new(Alias::new("staffNoteById")).string().null())
                    .col(ColumnDef::new(Alias::new("staffNoteAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("moodLabel")).string().null())
                    .col(ColumnDef::new(Alias::new("moodScore")).double().null())
                    .col(ColumnDef::new(Alias::new("peakToxicity")).double().null())
                    .col(ColumnDef::new(Alias::new("moodUpdatedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("source")).string().not_null().default("DISCORD"))
                    .col(ColumnDef::new(Alias::new("requesterEmail")).string().null())
                    .col(ColumnDef::new(Alias::new("webAccessToken")).string().null().unique_key())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("tickets_guildId_fkey")
                    .from(Alias::new("tickets"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tickets_guildId_createdAt_idx")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tickets_guildId_status_createdAt_idx")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tickets_guildId_userId_status_idx")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tickets_guildId_status_inactivityAlertSent_idx")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .col(Alias::new("inactivityAlertSent"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tickets_closeRequestedAt_idx")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("closeRequestedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tickets_guildId_transcriptId_idx")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("transcriptId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tickets_guildId_closedAt_idx")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("closedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tickets_guildId_claimedById_status_idx")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("claimedById"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tickets_status_queuedAt_idx")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("status"))
                    .col(Alias::new("queuedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tickets_guildId_requesterEmail_idx")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("requesterEmail"))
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
                    .name("tickets_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("tickets_guildId_createdAt_idx").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("tickets_guildId_status_createdAt_idx").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("tickets_guildId_userId_status_idx").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("tickets_guildId_status_inactivityAlertSent_idx").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("tickets_closeRequestedAt_idx").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("tickets_guildId_transcriptId_idx").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("tickets_guildId_closedAt_idx").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("tickets_guildId_claimedById_status_idx").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("tickets_status_queuedAt_idx").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("tickets_guildId_requesterEmail_idx").table(Alias::new("tickets")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("tickets"))
                .to_owned())
            .await?;
        Ok(())
}
}
