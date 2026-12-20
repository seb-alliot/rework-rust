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
                    .table(Alias::new("marketplace_transactions"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("listing_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("seller_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("buyer_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("item_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("quantity")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("price")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("upgrade")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("marketplace_transactions_guild_id_guilds_fkey")
                    .from(Alias::new("marketplace_transactions"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("marketplace_transactions_listing_id_marketplace_listings_fkey")
                    .from(Alias::new("marketplace_transactions"), Alias::new("listing_id"))
                    .to(Alias::new("marketplace_listings"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_marketplace_transactions_guild_id_seller_id")
                    .table(Alias::new("marketplace_transactions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("seller_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_marketplace_transactions_guild_id_buyer_id")
                    .table(Alias::new("marketplace_transactions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("buyer_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_marketplace_transactions_guild_id_created_at")
                    .table(Alias::new("marketplace_transactions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_marketplace_transactions_guild_id_item_id_created_at")
                    .table(Alias::new("marketplace_transactions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("item_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("marketplace_transactions"))
                    .name("marketplace_transactions_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("marketplace_transactions"))
                    .name("marketplace_transactions_listing_id_marketplace_listings_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_marketplace_transactions_guild_id_seller_id").table(Alias::new("marketplace_transactions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_marketplace_transactions_guild_id_buyer_id").table(Alias::new("marketplace_transactions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_marketplace_transactions_guild_id_created_at").table(Alias::new("marketplace_transactions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_marketplace_transactions_guild_id_item_id_created_at").table(Alias::new("marketplace_transactions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("marketplace_transactions"))
                .to_owned())
            .await?;
        Ok(())
}
}
