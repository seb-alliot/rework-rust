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
                    .table(Alias::new("ranked_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("rp_per_xp")).double().not_null().default(0.35))
                    .col(ColumnDef::new(Alias::new("reaction_rp")).integer().not_null().default(2))
                    .col(ColumnDef::new(Alias::new("reaction_daily_cap")).integer().not_null().default(15))
                    .col(ColumnDef::new(Alias::new("daily_rp_cap")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("streak_enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("streak_bonus_per_day")).double().not_null().default(0.05))
                    .col(ColumnDef::new(Alias::new("streak_max_bonus")).double().not_null().default(0.5))
                    .col(ColumnDef::new(Alias::new("streak_grace_days")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("streak_weekly_freezes")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("streak_max_freezes")).integer().not_null().default(2))
                    .col(ColumnDef::new(Alias::new("decay_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("decay_grace_days")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("decay_rp_per_day")).integer().not_null().default(25))
                    .col(ColumnDef::new(Alias::new("decay_percent_per_day")).double().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("decay_floor_tier_key")).string().null())
                    .col(ColumnDef::new(Alias::new("ladder")).json().null())
                    .col(ColumnDef::new(Alias::new("ladder_tier_count")).integer().not_null().default(19))
                    .col(ColumnDef::new(Alias::new("ladder_base_rp")).integer().not_null().default(250))
                    .col(ColumnDef::new(Alias::new("ladder_exponent")).double().not_null().default(1.35))
                    .col(ColumnDef::new(Alias::new("ladder_divisions")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("tier_roles_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("tier_roles_exclusive")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("announce_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("announce_promotions")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("announce_demotions")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("announce_promotion_message")).string().null())
                    .col(ColumnDef::new(Alias::new("announce_demotion_message")).string().null())
                    .col(ColumnDef::new(Alias::new("global_leaderboard")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("ranked_configs_guild_id_guilds_fkey")
                    .from(Alias::new("ranked_configs"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("ranked_configs"))
                    .name("ranked_configs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("ranked_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
