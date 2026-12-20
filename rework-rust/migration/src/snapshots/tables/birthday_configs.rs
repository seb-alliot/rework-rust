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
                    .table(Alias::new("birthday_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("message")).string().null())
                    .col(ColumnDef::new(Alias::new("extra_messages")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("group_message")).string().null())
                    .col(ColumnDef::new(Alias::new("announce_hour")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("embed_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("embed_color")).string().null())
                    .col(ColumnDef::new(Alias::new("image_url")).string().null())
                    .col(ColumnDef::new(Alias::new("wish_button")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("dm_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("dm_message")).string().null())
                    .col(ColumnDef::new(Alias::new("reminder_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("last_reminder_on")).string().null())
                    .col(ColumnDef::new(Alias::new("calendar_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("calendar_message_id")).string().null())
                    .col(ColumnDef::new(Alias::new("calendar_key")).string().null())
                    .col(ColumnDef::new(Alias::new("gift_coins")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("gift_xp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("gift_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("gift_item_id")).string().null())
                    .col(ColumnDef::new(Alias::new("member_gifts")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("birthday_configs_guild_id_guilds_fkey")
                    .from(Alias::new("birthday_configs"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("birthday_configs"))
                    .name("birthday_configs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("birthday_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
