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
                    .table(Alias::new("clan_bet_participants"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("betId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("sideId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("clanId")).string().null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("JOINED"))
                    .col(ColumnDef::new(Alias::new("stake")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("escrow")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("debt")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("payout")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("debtRepaid")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("joinedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("clan_bet_participants_betId_fkey")
                    .from(Alias::new("clan_bet_participants"), Alias::new("betId"))
                    .to(Alias::new("clan_bets"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("clan_bet_participants_sideId_fkey")
                    .from(Alias::new("clan_bet_participants"), Alias::new("sideId"))
                    .to(Alias::new("clan_bet_sides"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("clan_bet_participants_betId_userKey_key")
                    .table(Alias::new("clan_bet_participants"))
                    .col(Alias::new("betId"))
                    .col(Alias::new("userKey"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("clan_bet_participants_betId_sideId_joinedAt_idx")
                    .table(Alias::new("clan_bet_participants"))
                    .col(Alias::new("betId"))
                    .col(Alias::new("sideId"))
                    .col(Alias::new("joinedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("clan_bet_participants_userId_status_idx")
                    .table(Alias::new("clan_bet_participants"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_clan_bet_participants_sideId")
                    .table(Alias::new("clan_bet_participants"))
                    .col(Alias::new("sideId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("clan_bet_participants"))
                    .name("clan_bet_participants_betId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("clan_bet_participants"))
                    .name("clan_bet_participants_sideId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("clan_bet_participants_betId_userKey_key").table(Alias::new("clan_bet_participants")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("clan_bet_participants_betId_sideId_joinedAt_idx").table(Alias::new("clan_bet_participants")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("clan_bet_participants_userId_status_idx").table(Alias::new("clan_bet_participants")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_clan_bet_participants_sideId").table(Alias::new("clan_bet_participants")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("clan_bet_participants"))
                .to_owned())
            .await?;
        Ok(())
}
}
