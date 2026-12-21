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
                    .table(Alias::new("lottery_purchases"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("lotteryId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("tickets")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("offer")).json().not_null())
                    .col(ColumnDef::new(Alias::new("offerKind")).string().not_null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("PAID"))
                    .col(ColumnDef::new(Alias::new("decidedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("decidedBy")).string().null())
                    .col(ColumnDef::new(Alias::new("noticeMessageId")).string().null())
                    .col(ColumnDef::new(Alias::new("refundedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("lottery_purchases_lotteryId_fkey")
                    .from(Alias::new("lottery_purchases"), Alias::new("lotteryId"))
                    .to(Alias::new("lotteries"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("lottery_purchases_lotteryId_refundedAt_idx")
                    .table(Alias::new("lottery_purchases"))
                    .col(Alias::new("lotteryId"))
                    .col(Alias::new("refundedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("lottery_purchases_lotteryId_status_idx")
                    .table(Alias::new("lottery_purchases"))
                    .col(Alias::new("lotteryId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("lottery_purchases_lotteryId_userId_offerKind_idx")
                    .table(Alias::new("lottery_purchases"))
                    .col(Alias::new("lotteryId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("offerKind"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("lottery_purchases"))
                    .name("lottery_purchases_lotteryId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("lottery_purchases_lotteryId_refundedAt_idx").table(Alias::new("lottery_purchases")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("lottery_purchases_lotteryId_status_idx").table(Alias::new("lottery_purchases")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("lottery_purchases_lotteryId_userId_offerKind_idx").table(Alias::new("lottery_purchases")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("lottery_purchases"))
                .to_owned())
            .await?;
        Ok(())
}
}
