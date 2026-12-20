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
                    .table(Alias::new("welcome_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("welcome_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("welcome_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("welcome_message")).string().not_null().default("Bienvenue {user} sur notre serveur ! 🎉"))
                    .col(ColumnDef::new(Alias::new("welcome_image_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("welcome_image_url")).string().null())
                    .col(ColumnDef::new(Alias::new("leave_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("leave_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("leave_message")).string().not_null().default("Au revoir {user}... 😢"))
                    .col(ColumnDef::new(Alias::new("boost_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("boost_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("boost_message")).string().not_null().default("Merci pour ton boost {user} ! 🚀"))
                    .col(ColumnDef::new(Alias::new("boost_image_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("boost_image_url")).string().null())
                    .col(ColumnDef::new(Alias::new("join_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("tag_auto_role_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("tag_auto_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("status_scan_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("status_scan_keyword")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("status_scan_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("status_scan_scope")).string().not_null().default("STATUS"))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("welcome_configs_guild_id_guilds_fkey")
                    .from(Alias::new("welcome_configs"), Alias::new("guild_id"))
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
                    .table(Alias::new("welcome_configs"))
                    .name("welcome_configs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("welcome_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
