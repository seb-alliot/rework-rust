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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().null())
                    .col(ColumnDef::new(Alias::new("data")).json().not_null())
                    .col(ColumnDef::new(Alias::new("include_messages")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("include_members")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("include_roles")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("include_channels")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("include_emojis")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("include_stickers")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("created_by_user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_by_username")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_by_tag")).string().null())
                    .col(ColumnDef::new(Alias::new("server_name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("server_icon")).string().null())
                    .col(ColumnDef::new(Alias::new("size_bytes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("roles_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("channels_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("members_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("messages_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("emojis_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("stickers_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("is_preset")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("preset_tags")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("server_backups_guild_id_guilds_fkey")
                    .from(Alias::new("server_backups"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_server_backups_guild_id_created_at")
                    .table(Alias::new("server_backups"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_server_backups_guild_id_is_preset")
                    .table(Alias::new("server_backups"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("is_preset"))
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
                    .name("server_backups_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_server_backups_guild_id_created_at").table(Alias::new("server_backups")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_server_backups_guild_id_is_preset").table(Alias::new("server_backups")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("server_backups"))
                .to_owned())
            .await?;
        Ok(())
}
}
