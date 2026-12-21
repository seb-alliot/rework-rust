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
                    .table(Alias::new("rpg_tower_profiles"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("shards"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("lifetimeShards"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("bestFloor"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("bestFloorAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("bestRooms"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("bestFloorAllTime"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("totalRuns"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("weekShards"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("weekStart")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("dailyStreak"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("dailyLastKey")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("upgrades"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "{}")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("claimedRewardIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("purchases"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "{}")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("discoveredRooms"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("pendingSettlement"))
                            .json()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updatedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("rpg_tower_profiles_guildId_fkey")
                            .from(Alias::new("rpg_tower_profiles"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_tower_profiles_guildId_userId_key")
                    .table(Alias::new("rpg_tower_profiles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_tower_profiles_guildId_bestFloor_idx")
                    .table(Alias::new("rpg_tower_profiles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("bestFloor"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("rpg_tower_profiles"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
