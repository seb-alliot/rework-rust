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
                    .table(Alias::new("auto_responses"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("triggerType")).string().not_null().default("MESSAGE"))
                    .col(ColumnDef::new(Alias::new("trigger")).string().not_null())
                    .col(ColumnDef::new(Alias::new("response")).string().null())
                    .col(ColumnDef::new(Alias::new("matchType")).string().not_null().default("CONTAINS"))
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("roleIdToAdd")).string().null())
                    .col(ColumnDef::new(Alias::new("roleIdToRemove")).string().null())
                    .col(ColumnDef::new(Alias::new("deleteTrigger")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("closeTicket")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("rejectForm")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("allowedRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("bannedRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("allowedChannelIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("bannedChannelIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("formId")).string().null())
                    .col(ColumnDef::new(Alias::new("formQuestionLabel")).string().null())
                    .col(ColumnDef::new(Alias::new("ticketTypeId")).string().null())
                    .col(ColumnDef::new(Alias::new("ticketQuestionLabel")).string().null())
                    .col(ColumnDef::new(Alias::new("reactions")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("actions")).json().null())
                    .col(ColumnDef::new(Alias::new("responseDestination")).string().not_null().default("DM"))
                    .col(ColumnDef::new(Alias::new("responseChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("relayToStaffServer")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("cooldownSeconds")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("cooldownScope")).string().not_null().default("CHANNEL"))
                    .col(ColumnDef::new(Alias::new("usageCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("lastUsedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("auto_responses_guildId_fkey")
                    .from(Alias::new("auto_responses"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("auto_responses_guildId_idx")
                    .table(Alias::new("auto_responses"))
                    .col(Alias::new("guildId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("auto_responses"))
                    .name("auto_responses_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("auto_responses_guildId_idx").table(Alias::new("auto_responses")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("auto_responses"))
                .to_owned())
            .await?;
        Ok(())
}
}
