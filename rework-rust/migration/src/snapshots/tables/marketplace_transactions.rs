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
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("listingId")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("sellerId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("buyerId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("itemId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("quantity")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("price")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("tax")).integer().null())
                    .col(ColumnDef::new(Alias::new("upgrade")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("marketplace_transactions_guildId_fkey")
                    .from(Alias::new("marketplace_transactions"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("marketplace_transactions_listingId_fkey")
                    .from(Alias::new("marketplace_transactions"), Alias::new("listingId"))
                    .to(Alias::new("marketplace_listings"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("marketplace_transactions_guildId_sellerId_idx")
                    .table(Alias::new("marketplace_transactions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("sellerId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("marketplace_transactions_guildId_buyerId_idx")
                    .table(Alias::new("marketplace_transactions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("buyerId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("marketplace_transactions_guildId_createdAt_idx")
                    .table(Alias::new("marketplace_transactions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("marketplace_transactions_guildId_itemId_createdAt_idx")
                    .table(Alias::new("marketplace_transactions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("itemId"))
                    .col(Alias::new("createdAt"))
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
                    .name("marketplace_transactions_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("marketplace_transactions"))
                    .name("marketplace_transactions_listingId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("marketplace_transactions_guildId_sellerId_idx").table(Alias::new("marketplace_transactions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("marketplace_transactions_guildId_buyerId_idx").table(Alias::new("marketplace_transactions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("marketplace_transactions_guildId_createdAt_idx").table(Alias::new("marketplace_transactions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("marketplace_transactions_guildId_itemId_createdAt_idx").table(Alias::new("marketplace_transactions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("marketplace_transactions"))
                .to_owned())
            .await?;
        Ok(())
}
}
