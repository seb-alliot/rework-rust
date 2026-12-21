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
                    .table(Alias::new("tag_automod_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("testMode")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("onJoin")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("onTagChange")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("exemptRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("exemptUserIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("alertChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("allowlistOnly")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("allowlistAction")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("allowlistDurationMin")).integer().null())
                    .col(ColumnDef::new(Alias::new("sharedListEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("sharedListAction")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("sharedListDurationMin")).integer().null())
                    .col(ColumnDef::new(Alias::new("presetCategories")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("presetAction")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("presetDurationMin")).integer().null())
                    .col(ColumnDef::new(Alias::new("presetExcluded")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("waveEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("waveMode")).string().not_null().default("ADAPTIVE"))
                    .col(ColumnDef::new(Alias::new("wavePreset")).string().not_null().default("NORMAL"))
                    .col(ColumnDef::new(Alias::new("waveThreshold")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("waveWindowSec")).integer().not_null().default(120))
                    .col(ColumnDef::new(Alias::new("waveAction")).string().not_null().default("JAIL"))
                    .col(ColumnDef::new(Alias::new("waveDurationMin")).integer().null())
                    .col(ColumnDef::new(Alias::new("waveBlockHours")).integer().not_null().default(24))
                    .col(ColumnDef::new(Alias::new("waveReportFleet")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("newAccountEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("newAccountDays")).integer().not_null().default(7))
                    .col(ColumnDef::new(Alias::new("newAccountScope")).string().not_null().default("UNKNOWN"))
                    .col(ColumnDef::new(Alias::new("newAccountAction")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("newAccountDurationMin")).integer().null())
                    .col(ColumnDef::new(Alias::new("massAdoptEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("massAdoptThreshold")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("massAdoptWindowMin")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("massAdoptAction")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("impersonationEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("impersonationAction")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("impersonationDurationMin")).integer().null())
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop()
                .table(Alias::new("tag_automod_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
