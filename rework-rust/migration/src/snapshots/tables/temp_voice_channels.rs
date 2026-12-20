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
                    .table(Alias::new("temp_voice_channels"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("creator_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("write_mode")).string().null())
                    .col(ColumnDef::new(Alias::new("rename_history")).json().null())
                    .col(ColumnDef::new(Alias::new("access_requests")).json().null())
                    .col(ColumnDef::new(Alias::new("generator_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("write_exceptions")).json().null())
                    .col(ColumnDef::new(Alias::new("visibility")).string().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("temp_voice_channels_guild_id_guilds_fkey")
                    .from(Alias::new("temp_voice_channels"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_temp_voice_channels_guild_id")
                    .table(Alias::new("temp_voice_channels"))
                    .col(Alias::new("guild_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("temp_voice_channels"))
                    .name("temp_voice_channels_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_temp_voice_channels_guild_id").table(Alias::new("temp_voice_channels")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("temp_voice_channels"))
                .to_owned())
            .await?;
        Ok(())
}
}
