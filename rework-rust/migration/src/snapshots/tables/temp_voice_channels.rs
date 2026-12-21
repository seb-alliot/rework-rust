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
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("creatorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("roleId")).string().null())
                    .col(ColumnDef::new(Alias::new("writeMode")).string().null())
                    .col(ColumnDef::new(Alias::new("renameHistory")).json().null())
                    .col(ColumnDef::new(Alias::new("accessRequests")).json().null())
                    .col(ColumnDef::new(Alias::new("generatorChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("writeExceptions")).json().null())
                    .col(ColumnDef::new(Alias::new("visibility")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("temp_voice_channels_guildId_fkey")
                    .from(Alias::new("temp_voice_channels"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("temp_voice_channels_guildId_idx")
                    .table(Alias::new("temp_voice_channels"))
                    .col(Alias::new("guildId"))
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
                    .name("temp_voice_channels_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("temp_voice_channels_guildId_idx").table(Alias::new("temp_voice_channels")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("temp_voice_channels"))
                .to_owned())
            .await?;
        Ok(())
}
}
