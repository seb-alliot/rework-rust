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
                    .table(Alias::new("guild_daily_stats"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("date_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("total_members")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("online_members")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("idle_members")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("dnd_members")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("offline_members")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("total_bots")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("total_humans")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("messages_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("reactions_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("voice_minutes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("voice_sessions_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("members_joined")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("members_left")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("sanctions_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("warns_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("kicks_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("timeouts_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("bans_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("active_members")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("active_voice_members")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("peak_online")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("peak_voice")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("tag_holders")).integer().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("guild_daily_stats_guild_id_guilds_fkey")
                    .from(Alias::new("guild_daily_stats"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("guild_daily_stats_guild_id_date_key_uniq")
                    .table(Alias::new("guild_daily_stats"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("date_key"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("guild_daily_stats"))
                    .name("guild_daily_stats_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("guild_daily_stats_guild_id_date_key_uniq").table(Alias::new("guild_daily_stats")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("guild_daily_stats"))
                .to_owned())
            .await?;
        Ok(())
}
}
