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
                    .table(Alias::new("rpg_black_market_offers"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("sessionId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("itemId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("price")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("discount")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("stock")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("purchased")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_black_market_offers_sessionId_fkey")
                    .from(Alias::new("rpg_black_market_offers"), Alias::new("sessionId"))
                    .to(Alias::new("rpg_black_market_sessions"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_black_market_offers_itemId_fkey")
                    .from(Alias::new("rpg_black_market_offers"), Alias::new("itemId"))
                    .to(Alias::new("rpg_items"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_black_market_offers_sessionId_userId_itemId_key")
                    .table(Alias::new("rpg_black_market_offers"))
                    .col(Alias::new("sessionId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("itemId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_black_market_offers_sessionId_userId_idx")
                    .table(Alias::new("rpg_black_market_offers"))
                    .col(Alias::new("sessionId"))
                    .col(Alias::new("userId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_black_market_offers_itemId")
                    .table(Alias::new("rpg_black_market_offers"))
                    .col(Alias::new("itemId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_black_market_offers"))
                    .name("rpg_black_market_offers_sessionId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_black_market_offers"))
                    .name("rpg_black_market_offers_itemId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_black_market_offers_sessionId_userId_itemId_key").table(Alias::new("rpg_black_market_offers")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_black_market_offers_sessionId_userId_idx").table(Alias::new("rpg_black_market_offers")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_black_market_offers_itemId").table(Alias::new("rpg_black_market_offers")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_black_market_offers"))
                .to_owned())
            .await?;
        Ok(())
}
}
