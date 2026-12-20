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
                    .table(Alias::new("dc_voice_sessions"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("joined_at")).timestamp_with_time_zone().not_null())
                    .col(ColumnDef::new(Alias::new("left_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("dc_voice_sessions_guild_id_guilds_fkey")
                    .from(Alias::new("dc_voice_sessions"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_dc_voice_sessions_guild_id_user_id_joined_at")
                    .table(Alias::new("dc_voice_sessions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("joined_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_dc_voice_sessions_guild_id_channel_id_joined_at")
                    .table(Alias::new("dc_voice_sessions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("channel_id"))
                    .col(Alias::new("joined_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("dc_voice_sessions"))
                    .name("dc_voice_sessions_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_dc_voice_sessions_guild_id_user_id_joined_at").table(Alias::new("dc_voice_sessions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_dc_voice_sessions_guild_id_channel_id_joined_at").table(Alias::new("dc_voice_sessions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("dc_voice_sessions"))
                .to_owned())
            .await?;
        Ok(())
}
}
