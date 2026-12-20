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
                    .table(Alias::new("channel_link_groups"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("name")).string().null())
                    .col(ColumnDef::new(Alias::new("owner_guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("relay_text")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("relay_images")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("relay_embeds")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("relay_reactions")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("relay_edits")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("relay_deletes")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("relay_threads")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("relay_polls")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("relay_pins")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("update_topic")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("created_by_user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("channel_link_groups_owner_guild_id_guilds_fkey")
                    .from(Alias::new("channel_link_groups"), Alias::new("owner_guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_channel_link_groups_owner_guild_id")
                    .table(Alias::new("channel_link_groups"))
                    .col(Alias::new("owner_guild_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_channel_link_groups_enabled")
                    .table(Alias::new("channel_link_groups"))
                    .col(Alias::new("enabled"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("channel_link_groups"))
                    .name("channel_link_groups_owner_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_channel_link_groups_owner_guild_id").table(Alias::new("channel_link_groups")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_channel_link_groups_enabled").table(Alias::new("channel_link_groups")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("channel_link_groups"))
                .to_owned())
            .await?;
        Ok(())
}
}
