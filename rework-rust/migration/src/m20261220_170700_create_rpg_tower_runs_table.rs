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
                    .col(ColumnDef::new(Alias::new("profile_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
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
                        ColumnDef::new(Alias::new("shards_earned"))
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
                    .col(ColumnDef::new(Alias::new("daily_key")).string().null())
                    .col(ColumnDef::new(Alias::new("clan_event_id")).string().null())
                    .col(ColumnDef::new(Alias::new("clan_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("floors_cleared"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("rooms_explored"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("killed_by")).string().null())
                    .col(ColumnDef::new(Alias::new("death_room")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("death_floor_key"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("floor_keys"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(ColumnDef::new(Alias::new("ghost_gear")).json().null())
                    .col(
                        ColumnDef::new(Alias::new("ghost_claimed_by"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("started_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("last_action_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("ended_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("rpg_tower_runs_profile_id_rpg_tower_profiles_fkey")
                            .from(Alias::new("rpg_tower_runs"), Alias::new("profile_id"))
                            .to(Alias::new("rpg_tower_profiles"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_tower_runs_profile_id_status")
                    .table(Alias::new("rpg_tower_runs"))
                    .col(Alias::new("profile_id"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_tower_runs_guild_id_user_id_status")
                    .table(Alias::new("rpg_tower_runs"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_tower_runs_guild_id_mode_daily_key")
                    .table(Alias::new("rpg_tower_runs"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("mode"))
                    .col(Alias::new("daily_key"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_tower_runs_guild_id_death_floor_key")
                    .table(Alias::new("rpg_tower_runs"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("death_floor_key"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_tower_runs_clan_event_id_user_id")
                    .table(Alias::new("rpg_tower_runs"))
                    .col(Alias::new("clan_event_id"))
                    .col(Alias::new("user_id"))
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
