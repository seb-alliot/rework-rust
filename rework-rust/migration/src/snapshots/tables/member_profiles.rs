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
                    .table(Alias::new("member_profiles"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_tag")).string().null())
                    .col(ColumnDef::new(Alias::new("username")).string().null())
                    .col(ColumnDef::new(Alias::new("global_name")).string().null())
                    .col(ColumnDef::new(Alias::new("display_name")).string().null())
                    .col(ColumnDef::new(Alias::new("avatar_url")).string().null())
                    .col(ColumnDef::new(Alias::new("banner_url")).string().null())
                    .col(ColumnDef::new(Alias::new("accent_color")).integer().null())
                    .col(ColumnDef::new(Alias::new("locale")).string().null())
                    .col(ColumnDef::new(Alias::new("is_bot")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("bio")).string().null())
                    .col(ColumnDef::new(Alias::new("is_profile_private")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("account_created_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("guild_joined_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("guild_left_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("first_seen_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("last_seen_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("onboarding_completed_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("last_message_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("last_message_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("message_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("voice_session_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("voice_time_seconds")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("voice_last_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("voice_last_joined_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("voice_last_left_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("last_reaction_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("last_dashboard_login_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("interaction_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("ghost_status")).string().null())
                    .col(ColumnDef::new(Alias::new("ghost_computed_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("roles_snapshot")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("primary_guild_id")).string().null())
                    .col(ColumnDef::new(Alias::new("primary_guild_tag")).string().null())
                    .col(ColumnDef::new(Alias::new("primary_guild_badge")).string().null())
                    .col(ColumnDef::new(Alias::new("primary_guild_updated_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("boosting_since")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("is_suspected_dc")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("dc_score")).integer().null())
                    .col(ColumnDef::new(Alias::new("last_dc_alert_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("moderator_note")).string().null())
                    .col(ColumnDef::new(Alias::new("presence_tracking_opt_out")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("presence_opt_out_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("bump_reminder_ping_opt_out")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("temp_voice_write_no_ask")).json().null())
                    .col(ColumnDef::new(Alias::new("temp_voice_saved_settings")).json().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("member_profiles_guild_id_guilds_fkey")
                    .from(Alias::new("member_profiles"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_profiles_guild_id_user_id_uniq")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_profiles_guild_id_last_seen_at")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("last_seen_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_profiles_guild_id_guild_joined_at")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("guild_joined_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_profiles_guild_id_last_message_at")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("last_message_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_profiles_guild_id_message_count")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("message_count"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_profiles_guild_id_username")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("username"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_profiles_guild_id_ghost_status")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("ghost_status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_profiles_guild_id_primary_guild_id")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("primary_guild_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_profiles_guild_id_boosting_since")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("boosting_since"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_profiles_user_id")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("user_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("member_profiles"))
                    .name("member_profiles_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("member_profiles_guild_id_user_id_uniq").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_profiles_guild_id_last_seen_at").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_profiles_guild_id_guild_joined_at").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_profiles_guild_id_last_message_at").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_profiles_guild_id_message_count").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_profiles_guild_id_username").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_profiles_guild_id_ghost_status").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_profiles_guild_id_primary_guild_id").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_profiles_guild_id_boosting_since").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_profiles_user_id").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("member_profiles"))
                .to_owned())
            .await?;
        Ok(())
}
}
