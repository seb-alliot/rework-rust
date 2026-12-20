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
                    .col(ColumnDef::new(Alias::new("lottery_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("tickets")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("offer")).json().not_null())
                    .col(ColumnDef::new(Alias::new("offer_kind")).string().not_null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("PAID"))
                    .col(ColumnDef::new(Alias::new("decided_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("decided_by")).string().null())
                    .col(ColumnDef::new(Alias::new("notice_message_id")).string().null())
                    .col(ColumnDef::new(Alias::new("refunded_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("lottery_purchases_lottery_id_lotteries_fkey")
                    .from(Alias::new("lottery_purchases"), Alias::new("lottery_id"))
                    .to(Alias::new("lotteries"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_lottery_purchases_lottery_id_refunded_at")
                    .table(Alias::new("lottery_purchases"))
                    .col(Alias::new("lottery_id"))
                    .col(Alias::new("refunded_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_lottery_purchases_lottery_id_status")
                    .table(Alias::new("lottery_purchases"))
                    .col(Alias::new("lottery_id"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_lottery_purchases_lottery_id_user_id_offer_kind")
                    .table(Alias::new("lottery_purchases"))
                    .col(Alias::new("lottery_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("offer_kind"))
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
                    .name("lottery_purchases_lottery_id_lotteries_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_lottery_purchases_lottery_id_refunded_at").table(Alias::new("lottery_purchases")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_lottery_purchases_lottery_id_status").table(Alias::new("lottery_purchases")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_lottery_purchases_lottery_id_user_id_offer_kind").table(Alias::new("lottery_purchases")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("lottery_purchases"))
                .to_owned())
            .await?;
        Ok(())
}
}
