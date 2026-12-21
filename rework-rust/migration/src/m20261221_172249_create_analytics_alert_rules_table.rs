// runique: from none
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("analytics_alert_rules"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("metric")).string().not_null())
                    .col(ColumnDef::new(Alias::new("condition")).string().not_null())
                    .col(ColumnDef::new(Alias::new("threshold")).double().not_null())
                    .col(ColumnDef::new(Alias::new("window")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("notifyChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("notifyUserIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("cooldownHours"))
                            .integer()
                            .not_null()
                            .default(24),
                    )
                    .col(ColumnDef::new(Alias::new("lastPeriodKey")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("lastTriggeredAt"))
                            .date_time()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdById"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updatedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("analytics_alert_rules_guildId_fkey")
                            .from(Alias::new("analytics_alert_rules"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("analytics_alert_rules_guildId_idx")
                    .table(Alias::new("analytics_alert_rules"))
                    .col(Alias::new("guildId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("analytics_alert_rules_enabled_idx")
                    .table(Alias::new("analytics_alert_rules"))
                    .col(Alias::new("enabled"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("analytics_alert_rules"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
