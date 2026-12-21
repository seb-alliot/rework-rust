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
                    .table(Alias::new("dashboard_feature_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("featureKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("featureName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(ColumnDef::new(Alias::new("secondaryChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("requiredRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("notificationRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("notifyViaDiscordChannel")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("notifyViaDM")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("notifyOnlyStaffRoles")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("loggingEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("userActivityTracking")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("metadata")).json().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("dashboard_feature_configs_guildId_fkey")
                    .from(Alias::new("dashboard_feature_configs"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("dashboard_feature_configs_guildId_featureKey_key")
                    .table(Alias::new("dashboard_feature_configs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("featureKey"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("dashboard_feature_configs_guildId_enabled_idx")
                    .table(Alias::new("dashboard_feature_configs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("enabled"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("dashboard_feature_configs"))
                    .name("dashboard_feature_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("dashboard_feature_configs_guildId_featureKey_key").table(Alias::new("dashboard_feature_configs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("dashboard_feature_configs_guildId_enabled_idx").table(Alias::new("dashboard_feature_configs")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("dashboard_feature_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
