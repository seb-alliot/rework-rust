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
                    .table(Alias::new("level_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("xp_min")).integer().not_null().default(15))
                    .col(ColumnDef::new(Alias::new("xp_max")).integer().not_null().default(25))
                    .col(ColumnDef::new(Alias::new("cooldown_seconds")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("vocal_xp_per_min")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("level_up_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("level_up_message")).string().not_null().default("Félicitations {user} ! Tu passes au niveau **{level}** ! 🎉"))
                    .col(ColumnDef::new(Alias::new("stack_rewards")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("ignored_channels")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("ignored_roles")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("xp_multipliers")).json().null())
                    .col(ColumnDef::new(Alias::new("length_bonus_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("length_bonus_threshold")).integer().not_null().default(200))
                    .col(ColumnDef::new(Alias::new("length_bonus_max_multiplier")).double().not_null().default(2.0))
                    .col(ColumnDef::new(Alias::new("curve_base_xp")).integer().not_null().default(100))
                    .col(ColumnDef::new(Alias::new("curve_linear_xp")).integer().not_null().default(200))
                    .col(ColumnDef::new(Alias::new("curve_exponent")).double().not_null().default(2.0))
                    .col(ColumnDef::new(Alias::new("max_level")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("voice_require_unmuted")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("voice_require_undeafened")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("voice_ignore_afk_channel")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("voice_min_members")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("daily_xp_cap")).integer().not_null().default(0))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("level_configs_guild_id_guilds_fkey")
                    .from(Alias::new("level_configs"), Alias::new("guild_id"))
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
                    .table(Alias::new("level_configs"))
                    .name("level_configs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("level_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
