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
                    .table(Alias::new("pulse_snapshots"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("date_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("score")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("activity_score")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("moderation_score")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("growth_score")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("engagement_score")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("health_score")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("total_messages")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("total_voice_minutes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("active_members")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("total_members")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("members_joined")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("members_left")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("sanctions_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("tickets_resolved")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("tickets_open")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("channels_healthy")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("channels_unhealthy")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("trend")).string().not_null().default("STABLE"))
                    .col(ColumnDef::new(Alias::new("trend_delta")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("alerts")).json().null())
                    .col(ColumnDef::new(Alias::new("model_version")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("pulse_snapshots_guild_id_guilds_fkey")
                    .from(Alias::new("pulse_snapshots"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("pulse_snapshots_guild_id_date_key_uniq")
                    .table(Alias::new("pulse_snapshots"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("date_key"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_pulse_snapshots_date_key_total_members")
                    .table(Alias::new("pulse_snapshots"))
                    .col(Alias::new("date_key"))
                    .col(Alias::new("total_members"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("pulse_snapshots"))
                    .name("pulse_snapshots_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("pulse_snapshots_guild_id_date_key_uniq").table(Alias::new("pulse_snapshots")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_pulse_snapshots_date_key_total_members").table(Alias::new("pulse_snapshots")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("pulse_snapshots"))
                .to_owned())
            .await?;
        Ok(())
}
}
