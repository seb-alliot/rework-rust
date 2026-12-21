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
                    .table(Alias::new("ranked_season_entries"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("seasonId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("rp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("rank")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("tierKey")).string().not_null().default("BRONZE_1"))
                    .col(ColumnDef::new(Alias::new("peakRp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("bestStreak")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("ranked_season_entries_guildId_fkey")
                    .from(Alias::new("ranked_season_entries"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("ranked_season_entries_seasonId_fkey")
                    .from(Alias::new("ranked_season_entries"), Alias::new("seasonId"))
                    .to(Alias::new("leveling_seasons"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ranked_season_entries_seasonId_userId_key")
                    .table(Alias::new("ranked_season_entries"))
                    .col(Alias::new("seasonId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ranked_season_entries_guildId_seasonId_idx")
                    .table(Alias::new("ranked_season_entries"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("seasonId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ranked_season_entries_seasonId_rp_idx")
                    .table(Alias::new("ranked_season_entries"))
                    .col(Alias::new("seasonId"))
                    .col(Alias::new("rp"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("ranked_season_entries"))
                    .name("ranked_season_entries_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("ranked_season_entries"))
                    .name("ranked_season_entries_seasonId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("ranked_season_entries_seasonId_userId_key").table(Alias::new("ranked_season_entries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("ranked_season_entries_guildId_seasonId_idx").table(Alias::new("ranked_season_entries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("ranked_season_entries_seasonId_rp_idx").table(Alias::new("ranked_season_entries")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("ranked_season_entries"))
                .to_owned())
            .await?;
        Ok(())
}
}
