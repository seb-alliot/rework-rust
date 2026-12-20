// runique: from none
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("welcome_thread_configs"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("guild_id"))
                            .string()
                            .not_null()
                            .unique_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("channel_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("thread_name_template"))
                            .string()
                            .not_null()
                            .default("👋 Bienvenue {username} !"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("thread_mode"))
                            .string()
                            .not_null()
                            .default("public"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("auto_archive_minutes"))
                            .integer()
                            .not_null()
                            .default(1440),
                    )
                    .col(
                        ColumnDef::new(Alias::new("typing_enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("inactivity_delete_enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("inactivity_delete_hours"))
                            .integer()
                            .not_null()
                            .default(48),
                    )
                    .col(
                        ColumnDef::new(Alias::new("webhook_name"))
                            .string()
                            .not_null()
                            .default("Kotbo"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("webhook_avatar_url"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("menu_enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("menu_style"))
                            .string()
                            .not_null()
                            .default("buttons"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("menu_placeholder"))
                            .string()
                            .not_null()
                            .default("Découvrir le serveur..."),
                    )
                    .col(
                        ColumnDef::new(Alias::new("embed_title"))
                            .string()
                            .not_null()
                            .default("Bienvenue sur {server} !"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("embed_description"))
                            .string()
                            .not_null()
                            .default(
                                "Explore les sections ci-dessous pour découvrir le serveur. 👇",
                            ),
                    )
                    .col(
                        ColumnDef::new(Alias::new("embed_color"))
                            .string()
                            .not_null()
                            .default("#5865F2"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("embed_image_url"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("embed_thumbnail_url"))
                            .string()
                            .null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("welcome_thread_configs_guild_id_guilds_fkey")
                            .from(Alias::new("welcome_thread_configs"), Alias::new("guild_id"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("welcome_thread_configs"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
