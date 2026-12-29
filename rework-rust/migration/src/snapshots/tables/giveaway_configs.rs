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
                    .table(Alias::new("giveaway_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("managerRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("requiredRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("blockedRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("minAccountAgeDays")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("minMemberAgeDays")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("minLevel")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("blockLinkedAccounts")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("bonusEntries")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("clanBonusEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("clanBonusWeight")).integer().not_null().default(2))
                    .col(ColumnDef::new(Alias::new("showBonusRoles")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("blockedUserIds")).array(ColumnType::Text).not_null().default("{}"))
                    .col(ColumnDef::new(Alias::new("showParticipantCount")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("showParticipantsButton")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("defaultChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("embedColorActive")).string().not_null().default("#5865F2"))
                    .col(ColumnDef::new(Alias::new("embedColorPending")).string().not_null().default("#FAA81A"))
                    .col(ColumnDef::new(Alias::new("embedColorEnded")).string().not_null().default("#ED4245"))
                    .col(ColumnDef::new(Alias::new("embedColorValidated")).string().not_null().default("#57F287"))
                    .col(ColumnDef::new(Alias::new("titleTemplate")).string().null())
                    .col(ColumnDef::new(Alias::new("descriptionTemplate")).string().null())
                    .col(ColumnDef::new(Alias::new("footerTemplate")).string().null())
                    .col(ColumnDef::new(Alias::new("thumbnailUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("imageUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("joinButtonLabel")).string().null())
                    .col(ColumnDef::new(Alias::new("joinButtonEmoji")).string().null())
                    .col(ColumnDef::new(Alias::new("joinButtonStyle")).string().not_null().default("PRIMARY"))
                    .col(ColumnDef::new(Alias::new("announceWinnersTemplate")).string().null())
                    .col(ColumnDef::new(Alias::new("announceNoWinnerTemplate")).string().null())
                    .col(ColumnDef::new(Alias::new("joinReplyTemplate")).string().null())
                    .col(ColumnDef::new(Alias::new("leaveReplyTemplate")).string().null())
                    .col(ColumnDef::new(Alias::new("deniedBlockedTemplate")).string().null())
                    .col(ColumnDef::new(Alias::new("deniedRequiredTemplate")).string().null())
                    .col(ColumnDef::new(Alias::new("deniedAccountAgeTemplate")).string().null())
                    .col(ColumnDef::new(Alias::new("deniedMemberAgeTemplate")).string().null())
                    .col(ColumnDef::new(Alias::new("deniedLevelTemplate")).string().null())
                    .col(ColumnDef::new(Alias::new("deniedLinkedTemplate")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("giveaway_configs_guildId_fkey")
                    .from(Alias::new("giveaway_configs"), Alias::new("guildId"))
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
                    .table(Alias::new("giveaway_configs"))
                    .name("giveaway_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("giveaway_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
