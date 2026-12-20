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
                    .table(Alias::new("rpg_market_offers"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("session_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("item_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("price")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("discount")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("stock")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("purchased")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_market_offers_session_id_rpg_market_sessions_fkey")
                    .from(Alias::new("rpg_market_offers"), Alias::new("session_id"))
                    .to(Alias::new("rpg_market_sessions"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_market_offers_item_id_rpg_items_fkey")
                    .from(Alias::new("rpg_market_offers"), Alias::new("item_id"))
                    .to(Alias::new("rpg_items"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_market_offers_session_id_user_id_item_id_uniq")
                    .table(Alias::new("rpg_market_offers"))
                    .col(Alias::new("session_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("item_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_market_offers_session_id_user_id")
                    .table(Alias::new("rpg_market_offers"))
                    .col(Alias::new("session_id"))
                    .col(Alias::new("user_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_market_offers_item_id")
                    .table(Alias::new("rpg_market_offers"))
                    .col(Alias::new("item_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_market_offers"))
                    .name("rpg_market_offers_session_id_rpg_market_sessions_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_market_offers"))
                    .name("rpg_market_offers_item_id_rpg_items_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_market_offers_session_id_user_id_item_id_uniq").table(Alias::new("rpg_market_offers")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_market_offers_session_id_user_id").table(Alias::new("rpg_market_offers")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_market_offers_item_id").table(Alias::new("rpg_market_offers")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_market_offers"))
                .to_owned())
            .await?;
        Ok(())
}
}
