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
                    .table(Alias::new("raid_protection_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("captchaEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("captchaChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("captchaUnverifiedRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("captchaVerifiedRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("captchaTimeoutMinutes")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("captchaMaxAttempts")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("captchaFailAction")).string().not_null().default("KICK"))
                    .col(ColumnDef::new(Alias::new("captchaLogChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("captchaMode")).string().not_null().default("IMAGE"))
                    .col(ColumnDef::new(Alias::new("captchaVoiceChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("captchaVoiceLocale")).string().not_null().default("FR"))
                    .col(ColumnDef::new(Alias::new("captchaVoiceQueueLimit")).integer().not_null().default(25))
                    .col(ColumnDef::new(Alias::new("captchaTrigger")).string().not_null().default("ALWAYS"))
                    .col(ColumnDef::new(Alias::new("captchaUseServerIcon")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("shieldLevel")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("shieldPanelChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("shieldPanelMessageId")).string().null())
                    .col(ColumnDef::new(Alias::new("shieldStatusChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("shieldState")).json().null())
                    .col(ColumnDef::new(Alias::new("shieldChangedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("shieldChangedBy")).string().null())
                    .col(ColumnDef::new(Alias::new("antiRaidEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("antiRaidJoinThreshold")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("antiRaidJoinWindowSec")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("antiRaidAction")).string().not_null().default("LOCK"))
                    .col(ColumnDef::new(Alias::new("antiRaidAlertChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("antiRaidAutoDisableMinutes")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("raidModeActive")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("raidModeActivatedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("raidModeManual")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("accountAgeGuardEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("accountAgeMinValue")).integer().not_null().default(7))
                    .col(ColumnDef::new(Alias::new("accountAgeMinUnit")).string().not_null().default("DAYS"))
                    .col(ColumnDef::new(Alias::new("accountAgeAction")).string().not_null().default("KICK"))
                    .col(ColumnDef::new(Alias::new("accountAgeAlertChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("accountAgeMessage")).string().not_null().default("Ton compte Discord est trop récent pour rejoindre ce serveur."))
                    .col(ColumnDef::new(Alias::new("accountAgeWhitelist")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("joinLockEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("joinLockUntil")).date_time().null())
                    .col(ColumnDef::new(Alias::new("joinLockKick")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("joinLockMessage")).string().not_null().default("Le serveur est temporairement fermé aux nouvelles arrivées. Merci de réessayer plus tard."))
                    .col(ColumnDef::new(Alias::new("dmLockEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("dmLockUntil")).date_time().null())
                    .col(ColumnDef::new(Alias::new("reportsEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("reportsChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("reportsCooldownSec")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("reportsAnonymous")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("tagRoleEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("tagRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("scamFilterEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("scamFilterAction")).string().not_null().default("DELETE_AND_TIMEOUT"))
                    .col(ColumnDef::new(Alias::new("scamFilterTimeoutMin")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("scamFilterCustomDomains")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("scamFilterWhitelist")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("scamFilterAlertChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("scamImageFilterEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("scamQrFilterEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("scamQrTrustedMessages")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("scamOcrEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("inviteGuardEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("inviteEmergencyEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("inviteRequireUnitary")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("inviteValidationEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("inviteSpamThreshold")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("inviteSpamWindowSec")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("inviteAlertChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("inviteBypassRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("rolePersistEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("rolePersistMode")).string().not_null().default("ALL"))
                    .col(ColumnDef::new(Alias::new("rolePersistRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("rolePersistMaxDays")).integer().not_null().default(90))
                    .col(ColumnDef::new(Alias::new("rolePersistStaff")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("otherInvitesMode")).string().not_null().default("OFF"))
                    .col(ColumnDef::new(Alias::new("otherFriendInvites")).string().not_null().default("FOLLOW"))
                    .col(ColumnDef::new(Alias::new("otherForwardsMode")).string().not_null().default("OFF"))
                    .col(ColumnDef::new(Alias::new("otherTagsMode")).string().not_null().default("OFF"))
                    .col(ColumnDef::new(Alias::new("otherServers")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("otherSanction")).string().not_null().default("DELETE"))
                    .col(ColumnDef::new(Alias::new("otherDurationMin")).integer().null().default(60))
                    .col(ColumnDef::new(Alias::new("fileFilterMode")).string().not_null().default("OFF"))
                    .col(ColumnDef::new(Alias::new("fileGroups")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("fileExtensions")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("fileRejectCorrupted")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("fileSanction")).string().not_null().default("DELETE"))
                    .col(ColumnDef::new(Alias::new("fileDurationMin")).integer().null().default(60))
                    .col(ColumnDef::new(Alias::new("jailRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("jailChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("jailStripRoles")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("discordQuarantineSyncEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("visionEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("visionSanction")).string().not_null().default("TIMEOUT"))
                    .col(ColumnDef::new(Alias::new("visionDurationMin")).integer().null().default(1440))
                    .col(ColumnDef::new(Alias::new("visionReviewChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("visionNotifyMember")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("visionUncertainDelete")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("raid_protection_configs_guildId_fkey")
                    .from(Alias::new("raid_protection_configs"), Alias::new("guildId"))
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
                    .table(Alias::new("raid_protection_configs"))
                    .name("raid_protection_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("raid_protection_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
