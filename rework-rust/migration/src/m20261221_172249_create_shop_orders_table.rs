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
                    .table(Alias::new("shop_orders"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("offerId")).string().null())
                    .col(ColumnDef::new(Alias::new("offerName")).string().not_null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("kind"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"ShopOfferKind\"").into_iden(),
                                    variants: vec![
                                        Alias::new("ROLE").into_iden(),
                                        Alias::new("ITEM").into_iden(),
                                        Alias::new("XP").into_iden(),
                                        Alias::new("SUBSCRIPTION").into_iden(),
                                        Alias::new("CUSTOM").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("buyerId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("recipientId"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("price")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("listPrice")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("promoCodeId")).string().null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"ShopOrderStatus\"").into_iden(),
                                    variants: vec![
                                        Alias::new("PENDING").into_iden(),
                                        Alias::new("COMPLETED").into_iden(),
                                        Alias::new("REFUSED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("source")).string().not_null())
                    .col(ColumnDef::new(Alias::new("note")).string().null())
                    .col(ColumnDef::new(Alias::new("decidedBy")).string().null())
                    .col(ColumnDef::new(Alias::new("decidedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("refusalReason")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("shop_orders_offerId_fkey")
                            .from(Alias::new("shop_orders"), Alias::new("offerId"))
                            .to(Alias::new("shop_offers"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("shop_orders_guildId_status_createdAt_idx")
                    .table(Alias::new("shop_orders"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("shop_orders_guildId_buyerId_createdAt_idx")
                    .table(Alias::new("shop_orders"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("buyerId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("shop_orders_guildId_recipientId_createdAt_idx")
                    .table(Alias::new("shop_orders"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("recipientId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("shop_orders_offerId_recipientId_idx")
                    .table(Alias::new("shop_orders"))
                    .col(Alias::new("offerId"))
                    .col(Alias::new("recipientId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("shop_orders")).to_owned())
            .await?;
        Ok(())
    }
}
