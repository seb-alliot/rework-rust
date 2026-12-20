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
                    .table(Alias::new("rpg_clan_tower_configs"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("guild_id"))
                            .string()
                            .not_null()
                            .unique_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("name"))
                            .string()
                            .not_null()
                            .default("Tour de clan"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("layouts"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("floors_updated_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("floors_after"))
                            .string()
                            .not_null()
                            .default("GENERATE"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("generated_fog"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("weekday"))
                            .integer()
                            .not_null()
                            .default(6),
                    )
                    .col(
                        ColumnDef::new(Alias::new("hour"))
                            .integer()
                            .not_null()
                            .default(18),
                    )
                    .col(
                        ColumnDef::new(Alias::new("duration_hours"))
                            .integer()
                            .not_null()
                            .default(48),
                    )
                    .col(
                        ColumnDef::new(Alias::new("points_per_floor"))
                            .integer()
                            .not_null()
                            .default(10),
                    )
                    .col(
                        ColumnDef::new(Alias::new("podium_points"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(
                                manager,
                                "[150,100,50]",
                            )),
                    )
                    .col(
                        ColumnDef::new(Alias::new("milestones"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(
                                manager,
                                "[10,25,50]",
                            )),
                    )
                    .col(
                        ColumnDef::new(Alias::new("announce_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updated_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("rpg_clan_tower_configs_guild_id_guilds_fkey")
                            .from(Alias::new("rpg_clan_tower_configs"), Alias::new("guild_id"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("rpg_clan_tower_configs"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
