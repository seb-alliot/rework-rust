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
                    .table(Alias::new("member_profiles"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userTag")).string().null())
                    .col(ColumnDef::new(Alias::new("username")).string().null())
                    .col(ColumnDef::new(Alias::new("globalName")).string().null())
                    .col(ColumnDef::new(Alias::new("displayName")).string().null())
                    .col(ColumnDef::new(Alias::new("avatarUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("bannerUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("accentColor")).integer().null())
                    .col(ColumnDef::new(Alias::new("locale")).string().null())
                    .col(ColumnDef::new(Alias::new("isBot")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("bio")).string().null())
                    .col(ColumnDef::new(Alias::new("isProfilePrivate")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("accountCreatedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("guildJoinedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("guildLeftAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("firstSeenAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("lastSeenAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("onboardingCompletedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("lastMessageAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("lastMessageChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("messageCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("voiceSessionCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("voiceTimeSeconds")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("voiceLastChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("voiceLastJoinedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("voiceLastLeftAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("lastReactionAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("lastDashboardLoginAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("interactionCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("ghostStatus")).string().null())
                    .col(ColumnDef::new(Alias::new("ghostComputedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("rolesSnapshot")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("primaryGuildId")).string().null())
                    .col(ColumnDef::new(Alias::new("primaryGuildTag")).string().null())
                    .col(ColumnDef::new(Alias::new("primaryGuildBadge")).string().null())
                    .col(ColumnDef::new(Alias::new("primaryGuildUpdatedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("boostingSince")).date_time().null())
                    .col(ColumnDef::new(Alias::new("isSuspectedDC")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("dcScore")).integer().null())
                    .col(ColumnDef::new(Alias::new("lastDcAlertAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("moderatorNote")).string().null())
                    .col(ColumnDef::new(Alias::new("presenceTrackingOptOut")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("presenceOptOutAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("bumpReminderPingOptOut")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("tempVoiceWriteNoAsk")).json().null())
                    .col(ColumnDef::new(Alias::new("tempVoiceSavedSettings")).json().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        runique_cli::migration::runtime::create_extension(manager, "unaccent").await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("member_profiles_guildId_fkey")
                    .from(Alias::new("member_profiles"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_profiles_guildId_userId_key")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_profiles_guildId_lastSeenAt_idx")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("lastSeenAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_profiles_guildId_guildJoinedAt_idx")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("guildJoinedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_profiles_guildId_lastMessageAt_idx")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("lastMessageAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_profiles_guildId_messageCount_idx")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("messageCount"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_profiles_guildId_username_idx")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("username"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_profiles_guildId_ghostStatus_idx")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("ghostStatus"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_profiles_guildId_primaryGuildId_idx")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("primaryGuildId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_profiles_guildId_boostingSince_idx")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("boostingSince"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_profiles_userId_idx")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("userId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_profiles_guildId_guildLeftAt_idx")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("guildLeftAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("member_profiles"))
                    .name("member_profiles_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("member_profiles_guildId_userId_key").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_profiles_guildId_lastSeenAt_idx").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_profiles_guildId_guildJoinedAt_idx").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_profiles_guildId_lastMessageAt_idx").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_profiles_guildId_messageCount_idx").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_profiles_guildId_username_idx").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_profiles_guildId_ghostStatus_idx").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_profiles_guildId_primaryGuildId_idx").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_profiles_guildId_boostingSince_idx").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_profiles_userId_idx").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_profiles_guildId_guildLeftAt_idx").table(Alias::new("member_profiles")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("member_profiles"))
                .to_owned())
            .await?;
        Ok(())
}
}
