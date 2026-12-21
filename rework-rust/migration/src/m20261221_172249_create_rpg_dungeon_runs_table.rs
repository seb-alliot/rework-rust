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
                    .table(Alias::new("rpg_dungeon_runs"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("dungeonId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("status"))
                            .string()
                            .not_null()
                            .default("ACTIVE"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("bossNames"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("floorsCleared"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("xpEarned"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("coinsEarned"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("loot"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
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
                            .name("rpg_dungeon_runs_dungeonId_fkey")
                            .from(Alias::new("rpg_dungeon_runs"), Alias::new("dungeonId"))
                            .to(Alias::new("rpg_dungeons"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("rpg_dungeon_runs_guildId_userId_fkey")
                            .from(Alias::new("rpg_dungeon_runs"), Alias::new("guildId"))
                            .from_col(Alias::new("userId"))
                            .to(Alias::new("rpg_profiles"), Alias::new("guildId"))
                            .to_col(Alias::new("userId"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_dungeon_runs_guildId_userId_status_idx")
                    .table(Alias::new("rpg_dungeon_runs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_dungeon_runs_dungeonId_userId_startedAt_idx")
                    .table(Alias::new("rpg_dungeon_runs"))
                    .col(Alias::new("dungeonId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("startedAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("rpg_dungeon_runs"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
