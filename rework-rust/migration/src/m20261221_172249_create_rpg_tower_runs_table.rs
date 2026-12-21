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
                    .table(Alias::new("rpg_tower_runs"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("profileId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("status"))
                            .string()
                            .not_null()
                            .default("ACTIVE"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("floor"))
                            .integer()
                            .not_null()
                            .default(1),
                    )
                    .col(
                        ColumnDef::new(Alias::new("version"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("state")).json().not_null())
                    .col(
                        ColumnDef::new(Alias::new("shardsEarned"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("mode"))
                            .string()
                            .not_null()
                            .default("CLASSIC"),
                    )
                    .col(ColumnDef::new(Alias::new("dailyKey")).string().null())
                    .col(ColumnDef::new(Alias::new("clanEventId")).string().null())
                    .col(ColumnDef::new(Alias::new("clanId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("floorsCleared"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("roomsExplored"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("killedBy")).string().null())
                    .col(ColumnDef::new(Alias::new("deathRoom")).string().null())
                    .col(ColumnDef::new(Alias::new("deathFloorKey")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("floorKeys"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(ColumnDef::new(Alias::new("ghostGear")).json().null())
                    .col(ColumnDef::new(Alias::new("ghostClaimedBy")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("startedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("lastActionAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(ColumnDef::new(Alias::new("endedAt")).date_time().null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("rpg_tower_runs_profileId_fkey")
                            .from(Alias::new("rpg_tower_runs"), Alias::new("profileId"))
                            .to(Alias::new("rpg_tower_profiles"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_tower_runs_profileId_status_idx")
                    .table(Alias::new("rpg_tower_runs"))
                    .col(Alias::new("profileId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_tower_runs_guildId_userId_status_idx")
                    .table(Alias::new("rpg_tower_runs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_tower_runs_guildId_mode_dailyKey_idx")
                    .table(Alias::new("rpg_tower_runs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("mode"))
                    .col(Alias::new("dailyKey"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_tower_runs_guildId_deathFloorKey_idx")
                    .table(Alias::new("rpg_tower_runs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("deathFloorKey"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_tower_runs_clanEventId_userId_idx")
                    .table(Alias::new("rpg_tower_runs"))
                    .col(Alias::new("clanEventId"))
                    .col(Alias::new("userId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("rpg_tower_runs")).to_owned())
            .await?;
        Ok(())
    }
}
