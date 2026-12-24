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
                    .table(Alias::new("automod_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("discordAutoModEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("spamEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("spamLimit")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("spamIntervalSeconds")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("spamAction")).string().not_null().default("TIMEOUT"))
                    .col(ColumnDef::new(Alias::new("spamGroupSlowmodeEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("spamGroupSlowmodeSeconds")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("spamGroupSlowmodeMinutes")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("preventiveSlowmodeEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("preventiveSlowmodeMsgThreshold")).integer().not_null().default(15))
                    .col(ColumnDef::new(Alias::new("preventiveSlowmodeMinUsers")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("preventiveSlowmodeWindowSec")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("preventiveSlowmodeSeconds")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("preventiveSlowmodeMinutes")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("linksEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("linksAction")).string().not_null().default("DELETE_AND_WARN"))
                    .col(ColumnDef::new(Alias::new("linksWhitelist")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("discordRulesWarn")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("linksLevel")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("hateSymbolsEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("hateSymbolsAction")).string().not_null().default("DELETE_AND_WARN"))
                    .col(ColumnDef::new(Alias::new("hateSymbolsAllowed")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("capsEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("capsThresholdPercent")).integer().not_null().default(80))
                    .col(ColumnDef::new(Alias::new("capsMinLength")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("emojisEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("emojisLimit")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("mentionsEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("mentionsLimit")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("ghostPingEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("ghostPingAction")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("antiEveryoneEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("antiEveryoneAction")).string().not_null().default("DELETE_AND_WARN"))
                    .col(ColumnDef::new(Alias::new("customWordsEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("customWordsAction")).string().not_null().default("BLOCK"))
                    .col(ColumnDef::new(Alias::new("customWords")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("customWordsAllowList")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("customWordsTimeoutSec")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("profanityEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("profanityPresetProfanity")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("profanityPresetSexual")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("profanityPresetSlurs")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("profanityAction")).string().not_null().default("BLOCK"))
                    .col(ColumnDef::new(Alias::new("profanityAllowList")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("profanityTimeoutSec")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("inviteFilterEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("inviteFilterAction")).string().not_null().default("BLOCK"))
                    .col(ColumnDef::new(Alias::new("inviteFilterAllowedGuilds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("inviteFilterTimeoutSec")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("antiBotEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("antiBotAction")).string().not_null().default("KICK"))
                    .col(ColumnDef::new(Alias::new("antiBotBypassUsers")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("antiBotRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("bypassRoles")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("bypassChannels")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("adminLockEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("adminLockAction")).string().not_null().default("BLOCK"))
                    .col(ColumnDef::new(Alias::new("adminLockSecurityRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("adminLockNotifyChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("adminLockStaffGrantAdmin")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("burstSuspendEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("burstSuspendFastLimit")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("burstSuspendFastWindowSec")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("burstSuspendSlowLimit")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("burstSuspendSlowWindowSec")).integer().not_null().default(60))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("automod_configs_guildId_fkey")
                    .from(Alias::new("automod_configs"), Alias::new("guildId"))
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
                    .table(Alias::new("automod_configs"))
                    .name("automod_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("automod_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
