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
                    .table(Alias::new("wellbeing_cases"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("subject_user_id")).string().null())
                    .col(ColumnDef::new(Alias::new("subject_name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(ColumnDef::new(Alias::new("category")).string().not_null().default("SOUTIEN"))
                    .col(ColumnDef::new(Alias::new("severity")).string().not_null().default("NORMAL"))
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("OPEN"))
                    .col(ColumnDef::new(Alias::new("summary")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_by_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_by_name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("source")).string().not_null().default("DASHBOARD"))
                    .col(ColumnDef::new(Alias::new("ticket_id")).string().null().unique_key())
                    .col(ColumnDef::new(Alias::new("assignee_id")).string().null())
                    .col(ColumnDef::new(Alias::new("review_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("review_reminded_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("stale_reminded_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("last_activity_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("deleted_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("deleted_by_id")).string().null())
                    .col(ColumnDef::new(Alias::new("deleted_by_name")).string().null())
                    .col(ColumnDef::new(Alias::new("purge_requested_by_id")).string().null())
                    .col(ColumnDef::new(Alias::new("purge_requested_by_name")).string().null())
                    .col(ColumnDef::new(Alias::new("purge_requested_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("purge_warned_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("tracking_code_hash")).string().null().unique_key())
                    .col(ColumnDef::new(Alias::new("closed_reason")).string().null())
                    .col(ColumnDef::new(Alias::new("follow_up_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("follow_up_sent_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("network_referent_id")).string().null())
                    .col(ColumnDef::new(Alias::new("network_referent_guild_id")).string().null())
                    .col(ColumnDef::new(Alias::new("stage")).string().null())
                    .col(ColumnDef::new(Alias::new("tag_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("wellbeing_cases_guild_id_guilds_fkey")
                    .from(Alias::new("wellbeing_cases"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_wellbeing_cases_guild_id_status")
                    .table(Alias::new("wellbeing_cases"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_wellbeing_cases_status_review_at")
                    .table(Alias::new("wellbeing_cases"))
                    .col(Alias::new("status"))
                    .col(Alias::new("review_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_wellbeing_cases_guild_id_deleted_at")
                    .table(Alias::new("wellbeing_cases"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("deleted_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_wellbeing_cases_status_follow_up_at")
                    .table(Alias::new("wellbeing_cases"))
                    .col(Alias::new("status"))
                    .col(Alias::new("follow_up_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_wellbeing_cases_network_referent_id")
                    .table(Alias::new("wellbeing_cases"))
                    .col(Alias::new("network_referent_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("wellbeing_cases"))
                    .name("wellbeing_cases_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_wellbeing_cases_guild_id_status").table(Alias::new("wellbeing_cases")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_wellbeing_cases_status_review_at").table(Alias::new("wellbeing_cases")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_wellbeing_cases_guild_id_deleted_at").table(Alias::new("wellbeing_cases")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_wellbeing_cases_status_follow_up_at").table(Alias::new("wellbeing_cases")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_wellbeing_cases_network_referent_id").table(Alias::new("wellbeing_cases")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("wellbeing_cases"))
                .to_owned())
            .await?;
        Ok(())
}
}
