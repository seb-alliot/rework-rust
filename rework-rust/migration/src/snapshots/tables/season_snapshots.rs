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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("season_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("xp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("level")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("rank")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("messages_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("voice_minutes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("season_snapshots_guild_id_guilds_fkey")
                    .from(Alias::new("season_snapshots"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("season_snapshots_season_id_leveling_seasons_fkey")
                    .from(Alias::new("season_snapshots"), Alias::new("season_id"))
                    .to(Alias::new("leveling_seasons"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("season_snapshots_season_id_user_id_uniq")
                    .table(Alias::new("season_snapshots"))
                    .col(Alias::new("season_id"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_season_snapshots_guild_id_season_id")
                    .table(Alias::new("season_snapshots"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("season_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_season_snapshots_season_id_xp")
                    .table(Alias::new("season_snapshots"))
                    .col(Alias::new("season_id"))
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
                    .name("season_snapshots_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("season_snapshots"))
                    .name("season_snapshots_season_id_leveling_seasons_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("season_snapshots_season_id_user_id_uniq").table(Alias::new("season_snapshots")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_season_snapshots_guild_id_season_id").table(Alias::new("season_snapshots")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_season_snapshots_season_id_xp").table(Alias::new("season_snapshots")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("season_snapshots"))
                .to_owned())
            .await?;
        Ok(())
}
}
