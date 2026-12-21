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
                    .table(Alias::new("community_sites"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("guildId"))
                            .string()
                            .not_null()
                            .unique_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("slug"))
                            .string()
                            .not_null()
                            .unique_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("published"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("name")).string().null())
                    .col(ColumnDef::new(Alias::new("tagline")).string().null())
                    .col(ColumnDef::new(Alias::new("logoUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("bannerUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("faviconUrl")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("theme"))
                            .string()
                            .not_null()
                            .default("azur"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("themeSettings"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "{}")),
                    )
                    .col(ColumnDef::new(Alias::new("customCss")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("navigation"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(ColumnDef::new(Alias::new("homePageId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("staffPage"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "{}")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("settings"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "{}")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("rewards"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "{}")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("wikiEditorRoleIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("blogEditorRoleIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("wikiAnnounceChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("blogAnnounceChannelId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("suspendedAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("suspendedReason"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("suspendedById")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("createdById"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updatedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("community_sites_guildId_fkey")
                            .from(Alias::new("community_sites"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("community_sites_published_idx")
                    .table(Alias::new("community_sites"))
                    .col(Alias::new("published"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("community_sites"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
