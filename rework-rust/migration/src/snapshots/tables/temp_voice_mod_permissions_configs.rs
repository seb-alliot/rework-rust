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
                    .table(Alias::new("temp_voice_mod_permissions_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("can_rename")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("can_change_limit")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("can_lock")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("can_change_write_mode")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("can_kick_or_ban")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("can_reserve")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("can_transfer")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("panel_compact_mode")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("reservable_role_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("reservation_overflow")).string().not_null().default("ASK"))
                    .col(ColumnDef::new(Alias::new("reservation_fallback_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("panel_mode")).string().not_null().default("CLASSIC"))
                    .col(ColumnDef::new(Alias::new("state_layout")).string().not_null().default("GRID3"))
                    .col(ColumnDef::new(Alias::new("state_colors")).string().not_null().default("NEUTRAL"))
                    .col(ColumnDef::new(Alias::new("panel_components")).string().not_null().default("V2"))
                    .col(ColumnDef::new(Alias::new("reservation_fallback_mode")).string().not_null().default("ANY_ROLE"))
                    .col(ColumnDef::new(Alias::new("per_generator_presentation")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("handover_dm_enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("handover_delay_seconds")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("claim_embed_enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("claim_who")).string().not_null().default("present"))
                    .col(ColumnDef::new(Alias::new("moderator_claim_override")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("delete_when_empty")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("owner_mention_placement")).string().not_null().default("panel"))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("temp_voice_mod_permissions_configs_guild_id_guilds_fkey")
                    .from(Alias::new("temp_voice_mod_permissions_configs"), Alias::new("guild_id"))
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
                    .table(Alias::new("temp_voice_mod_permissions_configs"))
                    .name("temp_voice_mod_permissions_configs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("temp_voice_mod_permissions_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
