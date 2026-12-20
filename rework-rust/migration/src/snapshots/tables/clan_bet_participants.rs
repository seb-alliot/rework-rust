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
                    .col(ColumnDef::new(Alias::new("bet_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("side_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("clan_id")).string().null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("JOINED"))
                    .col(ColumnDef::new(Alias::new("stake")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("escrow")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("debt")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("payout")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("debt_repaid")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("joined_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("clan_bet_participants_bet_id_clan_bets_fkey")
                    .from(Alias::new("clan_bet_participants"), Alias::new("bet_id"))
                    .to(Alias::new("clan_bets"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("clan_bet_participants_side_id_clan_bet_sides_fkey")
                    .from(Alias::new("clan_bet_participants"), Alias::new("side_id"))
                    .to(Alias::new("clan_bet_sides"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("clan_bet_participants_bet_id_user_key_uniq")
                    .table(Alias::new("clan_bet_participants"))
                    .col(Alias::new("bet_id"))
                    .col(Alias::new("user_key"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_clan_bet_participants_bet_id_side_id_joined_at")
                    .table(Alias::new("clan_bet_participants"))
                    .col(Alias::new("bet_id"))
                    .col(Alias::new("side_id"))
                    .col(Alias::new("joined_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_clan_bet_participants_user_id_status")
                    .table(Alias::new("clan_bet_participants"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_clan_bet_participants_side_id")
                    .table(Alias::new("clan_bet_participants"))
                    .col(Alias::new("side_id"))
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
                    .name("clan_bet_participants_bet_id_clan_bets_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("clan_bet_participants"))
                    .name("clan_bet_participants_side_id_clan_bet_sides_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("clan_bet_participants_bet_id_user_key_uniq").table(Alias::new("clan_bet_participants")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_clan_bet_participants_bet_id_side_id_joined_at").table(Alias::new("clan_bet_participants")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_clan_bet_participants_user_id_status").table(Alias::new("clan_bet_participants")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_clan_bet_participants_side_id").table(Alias::new("clan_bet_participants")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("clan_bet_participants"))
                .to_owned())
            .await?;
        Ok(())
}
}
