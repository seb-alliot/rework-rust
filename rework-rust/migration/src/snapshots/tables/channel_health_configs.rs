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
                    .table(Alias::new("channel_health_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("alertChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("splitMode")).string().not_null().default("NOTIFY"))
                    .col(ColumnDef::new(Alias::new("archiveMode")).string().not_null().default("NOTIFY"))
                    .col(ColumnDef::new(Alias::new("analysisPeriodDays")).integer().not_null().default(14))
                    .col(ColumnDef::new(Alias::new("overloadMsgPerHour")).integer().not_null().default(120))
                    .col(ColumnDef::new(Alias::new("overloadUniqueUsers")).integer().not_null().default(80))
                    .col(ColumnDef::new(Alias::new("underusedMsgPerDay")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("underusedUniqueUsers")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("deadMsgPerWeek")).integer().not_null().default(2))
                    .col(ColumnDef::new(Alias::new("excludedChannelIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("archiveCategoryId")).string().null())
                    .col(ColumnDef::new(Alias::new("splitNameTemplate")).string().not_null().default("{name}-{number}"))
                    .col(ColumnDef::new(Alias::new("weeklyDigestEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("weeklyDigestDay")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("channel_health_configs_guildId_fkey")
                    .from(Alias::new("channel_health_configs"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("channel_health_configs"))
                    .name("channel_health_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("channel_health_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
