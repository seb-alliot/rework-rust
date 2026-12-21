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
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("staffUserId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelName")).string().null())
                    .col(ColumnDef::new(Alias::new("joinedAt")).date_time().not_null())
                    .col(ColumnDef::new(Alias::new("leftAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("durationSeconds")).integer().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_voice_sessions_staffUserId_fkey")
                    .from(Alias::new("staff_voice_sessions"), Alias::new("staffUserId"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_voice_sessions_guildId_staffUserId_idx")
                    .table(Alias::new("staff_voice_sessions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("staffUserId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_voice_sessions_joinedAt_idx")
                    .table(Alias::new("staff_voice_sessions"))
                    .col(Alias::new("joinedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_voice_sessions_staffUserId")
                    .table(Alias::new("staff_voice_sessions"))
                    .col(Alias::new("staffUserId"))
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
                    .name("staff_voice_sessions_staffUserId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_voice_sessions_guildId_staffUserId_idx").table(Alias::new("staff_voice_sessions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("staff_voice_sessions_joinedAt_idx").table(Alias::new("staff_voice_sessions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_voice_sessions_staffUserId").table(Alias::new("staff_voice_sessions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_voice_sessions"))
                .to_owned())
            .await?;
        Ok(())
}
}
