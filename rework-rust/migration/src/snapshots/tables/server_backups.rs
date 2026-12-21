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
                    .table(Alias::new("server_backups"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().null())
                    .col(ColumnDef::new(Alias::new("data")).json().not_null())
                    .col(ColumnDef::new(Alias::new("includeMessages")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("includeMembers")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("includeRoles")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("includeChannels")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("includeEmojis")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("includeStickers")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("createdByUserId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdByUsername")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdByTag")).string().null())
                    .col(ColumnDef::new(Alias::new("serverName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("serverIcon")).string().null())
                    .col(ColumnDef::new(Alias::new("sizeBytes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("rolesCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("channelsCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("membersCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("messagesCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("emojisCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("stickersCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("isPreset")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("presetTags")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("server_backups_guildId_fkey")
                    .from(Alias::new("server_backups"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("server_backups_guildId_createdAt_idx")
                    .table(Alias::new("server_backups"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("server_backups_guildId_isPreset_idx")
                    .table(Alias::new("server_backups"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("isPreset"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("server_backups"))
                    .name("server_backups_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("server_backups_guildId_createdAt_idx").table(Alias::new("server_backups")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("server_backups_guildId_isPreset_idx").table(Alias::new("server_backups")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("server_backups"))
                .to_owned())
            .await?;
        Ok(())
}
}
