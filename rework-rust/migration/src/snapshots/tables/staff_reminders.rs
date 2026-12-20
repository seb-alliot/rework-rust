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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("message")).string().not_null())
                    .col(ColumnDef::new(Alias::new("target_time")).timestamp_with_time_zone().not_null())
                    .col(ColumnDef::new(Alias::new("fired")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("task_id")).string().null())
                    .col(ColumnDef::new(Alias::new("call_id")).string().null())
                    .col(ColumnDef::new(Alias::new("meeting_id")).string().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_reminders_task_id_staff_tasks_fkey")
                    .from(Alias::new("staff_reminders"), Alias::new("task_id"))
                    .to(Alias::new("staff_tasks"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_reminders_call_id_staff_calls_fkey")
                    .from(Alias::new("staff_reminders"), Alias::new("call_id"))
                    .to(Alias::new("staff_calls"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_reminders_meeting_id_staff_meetings_fkey")
                    .from(Alias::new("staff_reminders"), Alias::new("meeting_id"))
                    .to(Alias::new("staff_meetings"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_reminders_guild_id_guilds_fkey")
                    .from(Alias::new("staff_reminders"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_reminders_guild_id_fired_target_time")
                    .table(Alias::new("staff_reminders"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("fired"))
                    .col(Alias::new("target_time"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_reminders_task_id")
                    .table(Alias::new("staff_reminders"))
                    .col(Alias::new("task_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_reminders_call_id")
                    .table(Alias::new("staff_reminders"))
                    .col(Alias::new("call_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_reminders_meeting_id")
                    .table(Alias::new("staff_reminders"))
                    .col(Alias::new("meeting_id"))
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
                    .name("staff_reminders_task_id_staff_tasks_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_reminders"))
                    .name("staff_reminders_call_id_staff_calls_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_reminders"))
                    .name("staff_reminders_meeting_id_staff_meetings_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_reminders"))
                    .name("staff_reminders_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_reminders_guild_id_fired_target_time").table(Alias::new("staff_reminders")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_reminders_task_id").table(Alias::new("staff_reminders")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_reminders_call_id").table(Alias::new("staff_reminders")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_reminders_meeting_id").table(Alias::new("staff_reminders")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_reminders"))
                .to_owned())
            .await?;
        Ok(())
}
}
