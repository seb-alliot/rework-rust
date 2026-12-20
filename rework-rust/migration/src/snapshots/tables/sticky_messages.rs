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
                    .table(Alias::new("sticky_messages"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("content")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("embed_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("embed_title")).string().null())
                    .col(ColumnDef::new(Alias::new("embed_color")).string().not_null().default("#5865F2"))
                    .col(ColumnDef::new(Alias::new("json_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("json_payload")).string().null())
                    .col(ColumnDef::new(Alias::new("webhook_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("webhook_name")).string().null())
                    .col(ColumnDef::new(Alias::new("webhook_avatar_url")).string().null())
                    .col(ColumnDef::new(Alias::new("webhook_id")).string().null())
                    .col(ColumnDef::new(Alias::new("webhook_token")).string().null())
                    .col(ColumnDef::new(Alias::new("message_threshold")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("cooldown_seconds")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("idle_repost_minutes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("last_message_id")).string().null())
                    .col(ColumnDef::new(Alias::new("last_posted_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("sticky_messages_guild_id_guilds_fkey")
                    .from(Alias::new("sticky_messages"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("sticky_messages_guild_id_channel_id_uniq")
                    .table(Alias::new("sticky_messages"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("channel_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_sticky_messages_guild_id")
                    .table(Alias::new("sticky_messages"))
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
                    .table(Alias::new("sticky_messages"))
                    .name("sticky_messages_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("sticky_messages_guild_id_channel_id_uniq").table(Alias::new("sticky_messages")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_sticky_messages_guild_id").table(Alias::new("sticky_messages")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("sticky_messages"))
                .to_owned())
            .await?;
        Ok(())
}
}
