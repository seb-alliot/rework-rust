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
                    .table(Alias::new("staff_reminders"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(ColumnDef::new(Alias::new("message")).string().not_null())
                    .col(ColumnDef::new(Alias::new("targetTime")).date_time().not_null())
                    .col(ColumnDef::new(Alias::new("fired")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("repeat")).string().null())
                    .col(ColumnDef::new(Alias::new("repeatFrom")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("taskId")).string().null())
                    .col(ColumnDef::new(Alias::new("callId")).string().null())
                    .col(ColumnDef::new(Alias::new("meetingId")).string().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_reminders_taskId_fkey")
                    .from(Alias::new("staff_reminders"), Alias::new("taskId"))
                    .to(Alias::new("staff_tasks"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_reminders_callId_fkey")
                    .from(Alias::new("staff_reminders"), Alias::new("callId"))
                    .to(Alias::new("staff_calls"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_reminders_meetingId_fkey")
                    .from(Alias::new("staff_reminders"), Alias::new("meetingId"))
                    .to(Alias::new("staff_meetings"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_reminders_guildId_fkey")
                    .from(Alias::new("staff_reminders"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_reminders_guildId_fired_targetTime_idx")
                    .table(Alias::new("staff_reminders"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("fired"))
                    .col(Alias::new("targetTime"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_reminders_taskId")
                    .table(Alias::new("staff_reminders"))
                    .col(Alias::new("taskId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_reminders_callId")
                    .table(Alias::new("staff_reminders"))
                    .col(Alias::new("callId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_reminders_meetingId")
                    .table(Alias::new("staff_reminders"))
                    .col(Alias::new("meetingId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_reminders"))
                    .name("staff_reminders_taskId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_reminders"))
                    .name("staff_reminders_callId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_reminders"))
                    .name("staff_reminders_meetingId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_reminders"))
                    .name("staff_reminders_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_reminders_guildId_fired_targetTime_idx").table(Alias::new("staff_reminders")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_reminders_taskId").table(Alias::new("staff_reminders")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_reminders_callId").table(Alias::new("staff_reminders")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_reminders_meetingId").table(Alias::new("staff_reminders")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_reminders"))
                .to_owned())
            .await?;
        Ok(())
}
}
