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
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("source")).string().null())
                    .col(ColumnDef::new(Alias::new("campaign")).string().null())
                    .col(ColumnDef::new(Alias::new("content")).string().null())
                    .col(ColumnDef::new(Alias::new("activationOrigin")).string().null())
                    .col(ColumnDef::new(Alias::new("instanceId")).string().null())
                    .col(ColumnDef::new(Alias::new("invitedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("dashboardFirstOpenedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("onboardingStartedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("onboardingCompletedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("onboardingLastStep")).string().null())
                    .col(ColumnDef::new(Alias::new("onboardingSteps")).json().null())
                    .col(ColumnDef::new(Alias::new("onboardingSeconds")).integer().null())
                    .col(ColumnDef::new(Alias::new("pricingViewedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("checkoutStartedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("checkoutAbandonedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("trialStartedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("trialEndsAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("trialConvertedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("firstPaidAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("plan")).string().not_null().default("FREE"))
                    .col(ColumnDef::new(Alias::new("interval")).string().null())
                    .col(ColumnDef::new(Alias::new("mrrCents")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("lifetimeCents")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("churnedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("churnReason")).string().null())
                    .col(ColumnDef::new(Alias::new("botRemovedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("reinstallCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("memberCountAtInvite")).integer().null())
                    .col(ColumnDef::new(Alias::new("memberCount")).integer().null())
                    .col(ColumnDef::new(Alias::new("serverKind")).string().null())
                    .col(ColumnDef::new(Alias::new("tracks")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("locale")).string().null())
                    .col(ColumnDef::new(Alias::new("timezone")).string().null())
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("guild_lifecycles_plan_churnedAt_idx")
                    .table(Alias::new("guild_lifecycles"))
                    .col(Alias::new("plan"))
                    .col(Alias::new("churnedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("guild_lifecycles_source_idx")
                    .table(Alias::new("guild_lifecycles"))
                    .col(Alias::new("source"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("guild_lifecycles_firstPaidAt_idx")
                    .table(Alias::new("guild_lifecycles"))
                    .col(Alias::new("firstPaidAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("guild_lifecycles_churnedAt_idx")
                    .table(Alias::new("guild_lifecycles"))
                    .col(Alias::new("churnedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("guild_lifecycles_invitedAt_idx")
                    .table(Alias::new("guild_lifecycles"))
                    .col(Alias::new("invitedAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("guild_lifecycles_plan_churnedAt_idx").table(Alias::new("guild_lifecycles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("guild_lifecycles_source_idx").table(Alias::new("guild_lifecycles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("guild_lifecycles_firstPaidAt_idx").table(Alias::new("guild_lifecycles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("guild_lifecycles_churnedAt_idx").table(Alias::new("guild_lifecycles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("guild_lifecycles_invitedAt_idx").table(Alias::new("guild_lifecycles")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("guild_lifecycles"))
                .to_owned())
            .await?;
        Ok(())
}
}
