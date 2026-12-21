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
                    .table(Alias::new("clan_debt_snapshots"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("season")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("amount")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("source")).string().not_null().default("BET"))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("clan_debt_snapshots_guildId_fkey")
                    .from(Alias::new("clan_debt_snapshots"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("clan_debt_snapshots_guildId_season_userId_key")
                    .table(Alias::new("clan_debt_snapshots"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("season"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("clan_debt_snapshots_guildId_season_idx")
                    .table(Alias::new("clan_debt_snapshots"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("season"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("clan_debt_snapshots"))
                    .name("clan_debt_snapshots_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("clan_debt_snapshots_guildId_season_userId_key").table(Alias::new("clan_debt_snapshots")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("clan_debt_snapshots_guildId_season_idx").table(Alias::new("clan_debt_snapshots")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("clan_debt_snapshots"))
                .to_owned())
            .await?;
        Ok(())
}
}
