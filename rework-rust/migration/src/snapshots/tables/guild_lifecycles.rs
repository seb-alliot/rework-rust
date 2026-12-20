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
                    .table(Alias::new("guild_lifecycles"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("source")).string().null())
                    .col(ColumnDef::new(Alias::new("campaign")).string().null())
                    .col(ColumnDef::new(Alias::new("content")).string().null())
                    .col(ColumnDef::new(Alias::new("activation_origin")).string().null())
                    .col(ColumnDef::new(Alias::new("instance_id")).string().null())
                    .col(ColumnDef::new(Alias::new("invited_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("dashboard_first_opened_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("onboarding_started_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("onboarding_completed_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("onboarding_last_step")).string().null())
                    .col(ColumnDef::new(Alias::new("onboarding_steps")).json().null())
                    .col(ColumnDef::new(Alias::new("onboarding_seconds")).integer().null())
                    .col(ColumnDef::new(Alias::new("pricing_viewed_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("checkout_started_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("checkout_abandoned_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("trial_started_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("trial_ends_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("trial_converted_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("first_paid_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("plan")).string().not_null().default("FREE"))
                    .col(ColumnDef::new(Alias::new("interval")).string().null())
                    .col(ColumnDef::new(Alias::new("mrr_cents")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("lifetime_cents")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("churned_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("churn_reason")).string().null())
                    .col(ColumnDef::new(Alias::new("bot_removed_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("reinstall_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("member_count_at_invite")).integer().null())
                    .col(ColumnDef::new(Alias::new("member_count")).integer().null())
                    .col(ColumnDef::new(Alias::new("server_kind")).string().null())
                    .col(ColumnDef::new(Alias::new("tracks")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("locale")).string().null())
                    .col(ColumnDef::new(Alias::new("timezone")).string().null())
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_guild_lifecycles_plan_churned_at")
                    .table(Alias::new("guild_lifecycles"))
                    .col(Alias::new("plan"))
                    .col(Alias::new("churned_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_guild_lifecycles_source")
                    .table(Alias::new("guild_lifecycles"))
                    .col(Alias::new("source"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_guild_lifecycles_first_paid_at")
                    .table(Alias::new("guild_lifecycles"))
                    .col(Alias::new("first_paid_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_guild_lifecycles_churned_at")
                    .table(Alias::new("guild_lifecycles"))
                    .col(Alias::new("churned_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_guild_lifecycles_invited_at")
                    .table(Alias::new("guild_lifecycles"))
                    .col(Alias::new("invited_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("idx_guild_lifecycles_plan_churned_at").table(Alias::new("guild_lifecycles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_guild_lifecycles_source").table(Alias::new("guild_lifecycles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_guild_lifecycles_first_paid_at").table(Alias::new("guild_lifecycles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_guild_lifecycles_churned_at").table(Alias::new("guild_lifecycles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_guild_lifecycles_invited_at").table(Alias::new("guild_lifecycles")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("guild_lifecycles"))
                .to_owned())
            .await?;
        Ok(())
}
}
