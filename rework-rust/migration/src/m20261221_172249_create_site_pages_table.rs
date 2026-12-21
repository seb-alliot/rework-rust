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
                    .table(Alias::new("site_pages"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("siteId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("kind"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"SitePageKind\"").into_iden(),
                                    variants: vec![
                                        Alias::new("PAGE").into_iden(),
                                        Alias::new("WIKI").into_iden(),
                                        Alias::new("BLOG").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("PAGE"),
                    )
                    .col(ColumnDef::new(Alias::new("slug")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(ColumnDef::new(Alias::new("excerpt")).string().null())
                    .col(ColumnDef::new(Alias::new("coverUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("icon")).string().null())
                    .col(ColumnDef::new(Alias::new("parentId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("sortOrder"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("tags"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("visibility"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"SiteVisibility\"").into_iden(),
                                    variants: vec![
                                        Alias::new("PUBLIC").into_iden(),
                                        Alias::new("MEMBERS").into_iden(),
                                        Alias::new("ROLES").into_iden(),
                                        Alias::new("STAFF").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("PUBLIC"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("visibleRoleIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("draftContent"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(
                                manager,
                                "{\"type\":\"doc\",\"content\":[]}",
                            )),
                    )
                    .col(ColumnDef::new(Alias::new("collabState")).blob().null())
                    .col(
                        ColumnDef::new(Alias::new("hasUnpublishedChanges"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(ColumnDef::new(Alias::new("publishedContent")).json().null())
                    .col(ColumnDef::new(Alias::new("publishedTitle")).string().null())
                    .col(ColumnDef::new(Alias::new("publishedAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("firstPublishedAt"))
                            .date_time()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("scheduledAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("archivedAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("commentsEnabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(ColumnDef::new(Alias::new("seoTitle")).string().null())
                    .col(ColumnDef::new(Alias::new("seoDescription")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("searchText"))
                            .string()
                            .not_null()
                            .default(""),
                    )
                    .col(ColumnDef::new(Alias::new("authorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("lastEditedById")).string().null())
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
                            .name("site_pages_siteId_fkey")
                            .from(Alias::new("site_pages"), Alias::new("siteId"))
                            .to(Alias::new("community_sites"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("site_pages_parentId_fkey")
                            .from(Alias::new("site_pages"), Alias::new("parentId"))
                            .to(Alias::new("site_pages"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("site_pages_siteId_kind_slug_key")
                    .table(Alias::new("site_pages"))
                    .col(Alias::new("siteId"))
                    .col(Alias::new("kind"))
                    .col(Alias::new("slug"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("site_pages_siteId_kind_parentId_sortOrder_idx")
                    .table(Alias::new("site_pages"))
                    .col(Alias::new("siteId"))
                    .col(Alias::new("kind"))
                    .col(Alias::new("parentId"))
                    .col(Alias::new("sortOrder"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("site_pages_siteId_kind_publishedAt_idx")
                    .table(Alias::new("site_pages"))
                    .col(Alias::new("siteId"))
                    .col(Alias::new("kind"))
                    .col(Alias::new("publishedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("site_pages_scheduledAt_idx")
                    .table(Alias::new("site_pages"))
                    .col(Alias::new("scheduledAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_site_pages_parentId")
                    .table(Alias::new("site_pages"))
                    .col(Alias::new("parentId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("site_pages")).to_owned())
            .await?;
        Ok(())
    }
}
