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
                    .table(Alias::new("marketplace_listings"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("seller_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("item_id")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("quantity"))
                            .integer()
                            .not_null()
                            .default(1),
                    )
                    .col(
                        ColumnDef::new(Alias::new("upgrade"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("enchants"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("kind"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("ListingType").into_iden(),
                                    variants: vec![
                                        Alias::new("FIXED_PRICE").into_iden(),
                                        Alias::new("AUCTION").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("FIXED_PRICE"),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("ListingStatus").into_iden(),
                                    variants: vec![
                                        Alias::new("ACTIVE").into_iden(),
                                        Alias::new("SOLD").into_iden(),
                                        Alias::new("CANCELLED").into_iden(),
                                        Alias::new("EXPIRED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("ACTIVE"),
                    )
                    .col(ColumnDef::new(Alias::new("price")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("current_bid")).integer().null())
                    .col(ColumnDef::new(Alias::new("bidder_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("expires_at"))
                            .timestamp_with_time_zone()
                            .not_null(),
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
                            .name("marketplace_listings_guild_id_guilds_fkey")
                            .from(Alias::new("marketplace_listings"), Alias::new("guild_id"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_marketplace_listings_guild_id_status")
                    .table(Alias::new("marketplace_listings"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_marketplace_listings_guild_id_seller_id")
                    .table(Alias::new("marketplace_listings"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("seller_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_marketplace_listings_guild_id_expires_at")
                    .table(Alias::new("marketplace_listings"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("expires_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("marketplace_listings"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
