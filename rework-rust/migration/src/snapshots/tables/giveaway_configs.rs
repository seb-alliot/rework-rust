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
                    .table(Alias::new("giveaway_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("manager_role_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("required_role_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("blocked_role_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("min_account_age_days")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("min_member_age_days")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("min_level")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("block_linked_accounts")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("bonus_entries")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("clan_bonus_enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("clan_bonus_weight")).integer().not_null().default(2))
                    .col(ColumnDef::new(Alias::new("show_bonus_roles")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("default_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("embed_color_active")).string().not_null().default("#5865F2"))
                    .col(ColumnDef::new(Alias::new("embed_color_pending")).string().not_null().default("#FAA81A"))
                    .col(ColumnDef::new(Alias::new("embed_color_ended")).string().not_null().default("#ED4245"))
                    .col(ColumnDef::new(Alias::new("embed_color_validated")).string().not_null().default("#57F287"))
                    .col(ColumnDef::new(Alias::new("title_template")).string().null())
                    .col(ColumnDef::new(Alias::new("description_template")).string().null())
                    .col(ColumnDef::new(Alias::new("footer_template")).string().null())
                    .col(ColumnDef::new(Alias::new("thumbnail_url")).string().null())
                    .col(ColumnDef::new(Alias::new("image_url")).string().null())
                    .col(ColumnDef::new(Alias::new("join_button_label")).string().null())
                    .col(ColumnDef::new(Alias::new("join_button_emoji")).string().null())
                    .col(ColumnDef::new(Alias::new("join_button_style")).string().not_null().default("PRIMARY"))
                    .col(ColumnDef::new(Alias::new("announce_winners_template")).string().null())
                    .col(ColumnDef::new(Alias::new("announce_no_winner_template")).string().null())
                    .col(ColumnDef::new(Alias::new("join_reply_template")).string().null())
                    .col(ColumnDef::new(Alias::new("leave_reply_template")).string().null())
                    .col(ColumnDef::new(Alias::new("denied_blocked_template")).string().null())
                    .col(ColumnDef::new(Alias::new("denied_required_template")).string().null())
                    .col(ColumnDef::new(Alias::new("denied_account_age_template")).string().null())
                    .col(ColumnDef::new(Alias::new("denied_member_age_template")).string().null())
                    .col(ColumnDef::new(Alias::new("denied_level_template")).string().null())
                    .col(ColumnDef::new(Alias::new("denied_linked_template")).string().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("giveaway_configs_guild_id_guilds_fkey")
                    .from(Alias::new("giveaway_configs"), Alias::new("guild_id"))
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
                    .table(Alias::new("giveaway_configs"))
                    .name("giveaway_configs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("giveaway_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
