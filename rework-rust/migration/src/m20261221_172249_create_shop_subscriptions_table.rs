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
                    .table(Alias::new("shop_subscriptions"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("offerId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("roleId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("price")).integer().not_null())
                    .col(
                        ColumnDef::new(Alias::new("periodDays"))
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"ShopSubscriptionStatus\"").into_iden(),
                                    variants: vec![
                                        Alias::new("ACTIVE").into_iden(),
                                        Alias::new("GRACE").into_iden(),
                                        Alias::new("ENDED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("ACTIVE"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("nextChargeAt"))
                            .date_time()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("graceUntil")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("cancelAtPeriodEnd"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("endedAt")).date_time().null())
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
                            .name("shop_subscriptions_offerId_fkey")
                            .from(Alias::new("shop_subscriptions"), Alias::new("offerId"))
                            .to(Alias::new("shop_offers"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("shop_subscriptions_member_key")
                    .table(Alias::new("shop_subscriptions"))
                    .col(Alias::new("offerId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("shop_subscriptions_status_nextChargeAt_idx")
                    .table(Alias::new("shop_subscriptions"))
                    .col(Alias::new("status"))
                    .col(Alias::new("nextChargeAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("shop_subscriptions_guildId_userId_idx")
                    .table(Alias::new("shop_subscriptions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("shop_subscriptions"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
