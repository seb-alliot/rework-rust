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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("offer_id")).string().null())
                    .col(ColumnDef::new(Alias::new("offer_name")).string().not_null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("kind"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("ShopOrderShopOfferKind").into_iden(),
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
                    .col(ColumnDef::new(Alias::new("buyer_id")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("recipient_id"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("price")).integer().not_null())
                    .col(
                        ColumnDef::new(Alias::new("list_price"))
                            .integer()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("promo_code_id")).string().null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("ShopOrderStatus").into_iden(),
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
                    .col(ColumnDef::new(Alias::new("decided_by")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("decided_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("refusal_reason")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("shop_orders_offer_id_shop_offers_fkey")
                            .from(Alias::new("shop_orders"), Alias::new("offer_id"))
                            .to(Alias::new("shop_offers"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_shop_orders_guild_id_status_created_at")
                    .table(Alias::new("shop_orders"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("status"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_shop_orders_guild_id_buyer_id_created_at")
                    .table(Alias::new("shop_orders"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("buyer_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_shop_orders_guild_id_recipient_id_created_at")
                    .table(Alias::new("shop_orders"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("recipient_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_shop_orders_offer_id_recipient_id")
                    .table(Alias::new("shop_orders"))
                    .col(Alias::new("offer_id"))
                    .col(Alias::new("recipient_id"))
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
