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
                    .table(Alias::new("starboard_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("upvote_emojis")).json().not_null().default("[\"👍\"]"))
                    .col(ColumnDef::new(Alias::new("downvote_emojis")).json().not_null().default("[\"👎\"]"))
                    .col(ColumnDef::new(Alias::new("threshold")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("count_embed_reactions")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("auto_react_embed")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("auto_react_channels")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("watched_channels")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("ignored_channels")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("allow_bots")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("ignore_author_votes")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("embed_color")).string().not_null().default("#F5C518"))
                    .col(ColumnDef::new(Alias::new("remove_below_threshold")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("max_message_age_days")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("channel_thresholds")).json().not_null().default("{}"))
                    .col(ColumnDef::new(Alias::new("blocked_user_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("reward_xp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("reward_coins")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("tiers")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("notify_author")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("starboard_configs_guild_id_guilds_fkey")
                    .from(Alias::new("starboard_configs"), Alias::new("guild_id"))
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
                    .table(Alias::new("starboard_configs"))
                    .name("starboard_configs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("starboard_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
