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
                    .col(ColumnDef::new(Alias::new("site_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("kind"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("SitePageKind").into_iden(),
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
                    .col(ColumnDef::new(Alias::new("cover_url")).string().null())
                    .col(ColumnDef::new(Alias::new("icon")).string().null())
                    .col(ColumnDef::new(Alias::new("parent_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("sort_order"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("tags"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("visibility"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("SiteVisibility").into_iden(),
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
                        ColumnDef::new(Alias::new("visible_role_ids"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("draft_content"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(
                                manager,
                                "{\"type\":\"doc\",\"content\":[]}",
                            )),
                    )
                    .col(ColumnDef::new(Alias::new("collab_state")).blob().null())
                    .col(
                        ColumnDef::new(Alias::new("has_unpublished_changes"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("published_content"))
                            .json()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("published_title"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("published_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("first_published_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("scheduled_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("archived_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("comments_enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(ColumnDef::new(Alias::new("seo_title")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("seo_description"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("search_text"))
                            .string()
                            .not_null()
                            .default(""),
                    )
                    .col(ColumnDef::new(Alias::new("author_id")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("last_edited_by_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updated_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("site_pages_site_id_community_sites_fkey")
                            .from(Alias::new("site_pages"), Alias::new("site_id"))
                            .to(Alias::new("community_sites"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("site_pages_parent_id_site_pages_fkey")
                            .from(Alias::new("site_pages"), Alias::new("parent_id"))
                            .to(Alias::new("site_pages"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("site_pages_site_id_kind_slug_uniq")
                    .table(Alias::new("site_pages"))
                    .col(Alias::new("site_id"))
                    .col(Alias::new("kind"))
                    .col(Alias::new("slug"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_site_pages_site_id_kind_parent_id_sort_order")
                    .table(Alias::new("site_pages"))
                    .col(Alias::new("site_id"))
                    .col(Alias::new("kind"))
                    .col(Alias::new("parent_id"))
                    .col(Alias::new("sort_order"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_site_pages_site_id_kind_published_at")
                    .table(Alias::new("site_pages"))
                    .col(Alias::new("site_id"))
                    .col(Alias::new("kind"))
                    .col(Alias::new("published_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_site_pages_scheduled_at")
                    .table(Alias::new("site_pages"))
                    .col(Alias::new("scheduled_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_site_pages_parent_id")
                    .table(Alias::new("site_pages"))
                    .col(Alias::new("parent_id"))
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
