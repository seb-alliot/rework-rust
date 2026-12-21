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
                    .table(Alias::new("analytics_report_schedules"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("frequency")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("weekday"))
                            .integer()
                            .not_null()
                            .default(1),
                    )
                    .col(
                        ColumnDef::new(Alias::new("monthDay"))
                            .integer()
                            .not_null()
                            .default(1),
                    )
                    .col(
                        ColumnDef::new(Alias::new("hour"))
                            .integer()
                            .not_null()
                            .default(9),
                    )
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("userIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("sections"))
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
                        ColumnDef::new(Alias::new("nextRunAt"))
                            .date_time()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("lastSentAt")).date_time().null())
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
                            .name("analytics_report_schedules_guildId_fkey")
                            .from(
                                Alias::new("analytics_report_schedules"),
                                Alias::new("guildId"),
                            )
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
                    .name("analytics_report_schedules_guildId_idx")
                    .table(Alias::new("analytics_report_schedules"))
                    .col(Alias::new("guildId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("analytics_report_schedules_enabled_nextRunAt_idx")
                    .table(Alias::new("analytics_report_schedules"))
                    .col(Alias::new("enabled"))
                    .col(Alias::new("nextRunAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("analytics_report_schedules"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
