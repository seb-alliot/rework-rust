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
                    .table(Alias::new("aegis_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("trainingConsent")).boolean().null())
                    .col(ColumnDef::new(Alias::new("trainingConsentById")).string().null())
                    .col(ColumnDef::new(Alias::new("trainingConsentAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("trainingSync")).json().null())
                    .col(ColumnDef::new(Alias::new("analyzedUntil")).date_time().null())
                    .col(ColumnDef::new(Alias::new("historySync")).json().null())
                    .col(ColumnDef::new(Alias::new("reviewThreshold")).integer().not_null().default(80))
                    .col(ColumnDef::new(Alias::new("autoThreshold")).integer().not_null().default(95))
                    .col(ColumnDef::new(Alias::new("autoAction")).string().not_null().default("DELETE_AND_WARN"))
                    .col(ColumnDef::new(Alias::new("warnWeight")).integer().not_null().default(2))
                    .col(ColumnDef::new(Alias::new("timeoutMinutes")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("notifyMember")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("reviewChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("exemptChannelIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("exemptRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("analyzeMessages")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("analyzeThreads")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("analyzeVoiceChats")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("analyzeExempt")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("analyzeEdits")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("analyzeNicknames")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("analyzeTickets")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("ticketPriorityBoost")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("analyzeToxicity")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("analyzeEmotions")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("analyzeTopics")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("conflictEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("conflictWindowSec")).integer().not_null().default(120))
                    .col(ColumnDef::new(Alias::new("conflictMessageThreshold")).integer().not_null().default(4))
                    .col(ColumnDef::new(Alias::new("conflictSlowmodeSec")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("conflictDurationMin")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("harassmentEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("harassmentWindowMin")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("harassmentThreshold")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("harassmentAction")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("harassmentLongDays")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("harassmentLongThreshold")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("distressEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("distressThreshold")).integer().not_null().default(95))
                    .col(ColumnDef::new(Alias::new("distressChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("distressCooldownHours")).integer().not_null().default(24))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("aegis_configs_guildId_fkey")
                    .from(Alias::new("aegis_configs"), Alias::new("guildId"))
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
                    .table(Alias::new("aegis_configs"))
                    .name("aegis_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("aegis_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
