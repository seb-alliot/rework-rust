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
                    .table(Alias::new("lottery_winners"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("lotteryId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("rank")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("prize")).json().not_null())
                    .col(ColumnDef::new(Alias::new("prizeKind")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("replacedUserIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(ColumnDef::new(Alias::new("paidAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("attempts"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("attemptedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(ColumnDef::new(Alias::new("failure")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("lottery_winners_lotteryId_fkey")
                            .from(Alias::new("lottery_winners"), Alias::new("lotteryId"))
                            .to(Alias::new("lotteries"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("lottery_winners_lotteryId_rank_key")
                    .table(Alias::new("lottery_winners"))
                    .col(Alias::new("lotteryId"))
                    .col(Alias::new("rank"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("lottery_winners_paidAt_prizeKind_attempts_idx")
                    .table(Alias::new("lottery_winners"))
                    .col(Alias::new("paidAt"))
                    .col(Alias::new("prizeKind"))
                    .col(Alias::new("attempts"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("lottery_winners"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
