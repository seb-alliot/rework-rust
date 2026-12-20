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
                    .table(Alias::new("tournaments"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("message_id")).string().null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("DRAFT"))
                    .col(ColumnDef::new(Alias::new("phases")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("max_entrants")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("required_role_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("result_role_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("vote_minutes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("votes_at_once")).integer().not_null().default(4))
                    .col(ColumnDef::new(Alias::new("team_size")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("draw_starts_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("draw_step_ms")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("draw_message_id")).string().null())
                    .col(ColumnDef::new(Alias::new("scheduled_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("published_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("started_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("finished_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("cancelled_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("created_by")).string().null())
                    .col(ColumnDef::new(Alias::new("announced_champion_id")).string().null())
                    .col(ColumnDef::new(Alias::new("discord_event_id")).string().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("tournaments_guild_id_guilds_fkey")
                    .from(Alias::new("tournaments"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tournaments_guild_id_created_at")
                    .table(Alias::new("tournaments"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("tournaments"))
                    .name("tournaments_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tournaments_guild_id_created_at").table(Alias::new("tournaments")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("tournaments"))
                .to_owned())
            .await?;
        Ok(())
}
}
