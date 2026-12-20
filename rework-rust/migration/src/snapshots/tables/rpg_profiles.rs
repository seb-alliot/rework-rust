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
                    .table(Alias::new("rpg_profiles"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("balance")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("last_daily")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("daily_streak")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("last_work")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("level")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("xp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("health")).integer().not_null().default(100))
                    .col(ColumnDef::new(Alias::new("max_health")).integer().not_null().default(100))
                    .col(ColumnDef::new(Alias::new("energy")).integer().not_null().default(100))
                    .col(ColumnDef::new(Alias::new("bonus_max_energy")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("reclass_vouchers")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("attack")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("defense")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("speed")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("class_name")).string().null())
                    .col(ColumnDef::new(Alias::new("stat_points")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("skill_points")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("weapon_id")).string().null())
                    .col(ColumnDef::new(Alias::new("armor_id")).string().null())
                    .col(ColumnDef::new(Alias::new("accessory_id")).string().null())
                    .col(ColumnDef::new(Alias::new("accessory2_id")).string().null())
                    .col(ColumnDef::new(Alias::new("accessory3_id")).string().null())
                    .col(ColumnDef::new(Alias::new("potion_id")).string().null())
                    .col(ColumnDef::new(Alias::new("total_monsters_killed")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("total_bosses_killed")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("total_fish_caught")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("last_fish")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("last_battle")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("last_boss_battle")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("favorite_item_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("tracked_monster_id")).string().null())
                    .col(ColumnDef::new(Alias::new("active_title_id")).string().null())
                    .col(ColumnDef::new(Alias::new("is_traveling")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("travel_destination")).string().null())
                    .col(ColumnDef::new(Alias::new("travel_duration_min")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("travel_started_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("last_event_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("last_travel_ended_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("last_energy_tick")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("daily_bet_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("daily_bet_window_start")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("last_transfer_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("rpg_guild_id")).string().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_profiles_active_title_id_rpg_titles_fkey")
                    .from(Alias::new("rpg_profiles"), Alias::new("active_title_id"))
                    .to(Alias::new("rpg_titles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_profiles_rpg_guild_id_rpg_guilds_fkey")
                    .from(Alias::new("rpg_profiles"), Alias::new("rpg_guild_id"))
                    .to(Alias::new("rpg_guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_profiles_guild_id_guilds_fkey")
                    .from(Alias::new("rpg_profiles"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_profiles_guild_id_user_id_uniq")
                    .table(Alias::new("rpg_profiles"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_profiles_guild_id_balance")
                    .table(Alias::new("rpg_profiles"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("balance"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_profiles_guild_id_level_xp")
                    .table(Alias::new("rpg_profiles"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("level"))
                    .col(Alias::new("xp"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_profiles_active_title_id")
                    .table(Alias::new("rpg_profiles"))
                    .col(Alias::new("active_title_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_profiles_rpg_guild_id")
                    .table(Alias::new("rpg_profiles"))
                    .col(Alias::new("rpg_guild_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_profiles"))
                    .name("rpg_profiles_active_title_id_rpg_titles_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_profiles"))
                    .name("rpg_profiles_rpg_guild_id_rpg_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_profiles"))
                    .name("rpg_profiles_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_profiles_guild_id_user_id_uniq").table(Alias::new("rpg_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_profiles_guild_id_balance").table(Alias::new("rpg_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_profiles_guild_id_level_xp").table(Alias::new("rpg_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_profiles_active_title_id").table(Alias::new("rpg_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_profiles_rpg_guild_id").table(Alias::new("rpg_profiles")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_profiles"))
                .to_owned())
            .await?;
        Ok(())
}
}
