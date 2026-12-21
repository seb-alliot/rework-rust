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
                    .table(Alias::new("season_snapshots"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("seasonId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("xp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("level")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("rank")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("messagesCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("voiceMinutes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("season_snapshots_guildId_fkey")
                    .from(Alias::new("season_snapshots"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("season_snapshots_seasonId_fkey")
                    .from(Alias::new("season_snapshots"), Alias::new("seasonId"))
                    .to(Alias::new("leveling_seasons"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("season_snapshots_seasonId_userId_key")
                    .table(Alias::new("season_snapshots"))
                    .col(Alias::new("seasonId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("season_snapshots_guildId_seasonId_idx")
                    .table(Alias::new("season_snapshots"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("seasonId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("season_snapshots_seasonId_xp_idx")
                    .table(Alias::new("season_snapshots"))
                    .col(Alias::new("seasonId"))
                    .col(Alias::new("xp"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("season_snapshots"))
                    .name("season_snapshots_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("season_snapshots"))
                    .name("season_snapshots_seasonId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("season_snapshots_seasonId_userId_key").table(Alias::new("season_snapshots")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("season_snapshots_guildId_seasonId_idx").table(Alias::new("season_snapshots")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("season_snapshots_seasonId_xp_idx").table(Alias::new("season_snapshots")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("season_snapshots"))
                .to_owned())
            .await?;
        Ok(())
}
}
