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
                        ColumnDef::new(Alias::new("guildId"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("threadNameTemplate"))
                            .string()
                            .not_null()
                            .default("👋 Bienvenue {username} !"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("threadMode"))
                            .string()
                            .not_null()
                            .default("public"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("autoArchiveMinutes"))
                            .integer()
                            .not_null()
                            .default(1440),
                    )
                    .col(
                        ColumnDef::new(Alias::new("typingEnabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("inactivityDeleteEnabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("inactivityDeleteHours"))
                            .integer()
                            .not_null()
                            .default(48),
                    )
                    .col(
                        ColumnDef::new(Alias::new("webhookName"))
                            .string()
                            .not_null()
                            .default("Kotbo"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("webhookAvatarUrl"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("menuEnabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("menuStyle"))
                            .string()
                            .not_null()
                            .default("buttons"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("menuPlaceholder"))
                            .string()
                            .not_null()
                            .default("Découvrir le serveur..."),
                    )
                    .col(
                        ColumnDef::new(Alias::new("embedTitle"))
                            .string()
                            .not_null()
                            .default("Bienvenue sur {server} !"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("embedDescription"))
                            .string()
                            .not_null()
                            .default(
                                "Explore les sections ci-dessous pour découvrir le serveur. 👇",
                            ),
                    )
                    .col(
                        ColumnDef::new(Alias::new("embedColor"))
                            .string()
                            .not_null()
                            .default("#5865F2"),
                    )
                    .col(ColumnDef::new(Alias::new("embedImageUrl")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("embedThumbnailUrl"))
                            .string()
                            .null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("welcome_thread_configs_guildId_fkey")
                            .from(Alias::new("welcome_thread_configs"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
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
