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
                    .table(Alias::new("staff_voice_sessions"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("staff_user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_name")).string().null())
                    .col(ColumnDef::new(Alias::new("joined_at")).timestamp_with_time_zone().not_null())
                    .col(ColumnDef::new(Alias::new("left_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("duration_seconds")).integer().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_voice_sessions_staff_user_id_staff_members_fkey")
                    .from(Alias::new("staff_voice_sessions"), Alias::new("staff_user_id"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_voice_sessions_guild_id_staff_user_id")
                    .table(Alias::new("staff_voice_sessions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("staff_user_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_voice_sessions_joined_at")
                    .table(Alias::new("staff_voice_sessions"))
                    .col(Alias::new("joined_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_voice_sessions_staff_user_id")
                    .table(Alias::new("staff_voice_sessions"))
                    .col(Alias::new("staff_user_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_voice_sessions"))
                    .name("staff_voice_sessions_staff_user_id_staff_members_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_voice_sessions_guild_id_staff_user_id").table(Alias::new("staff_voice_sessions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_voice_sessions_joined_at").table(Alias::new("staff_voice_sessions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_voice_sessions_staff_user_id").table(Alias::new("staff_voice_sessions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_voice_sessions"))
                .to_owned())
            .await?;
        Ok(())
}
}
