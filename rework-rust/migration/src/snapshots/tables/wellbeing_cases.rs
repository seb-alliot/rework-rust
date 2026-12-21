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
                    .table(Alias::new("wellbeing_cases"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("subjectUserId")).string().null())
                    .col(ColumnDef::new(Alias::new("subjectName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(ColumnDef::new(Alias::new("category")).string().not_null().default("SOUTIEN"))
                    .col(ColumnDef::new(Alias::new("severity")).string().not_null().default("NORMAL"))
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("OPEN"))
                    .col(ColumnDef::new(Alias::new("summary")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdById")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdByName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("source")).string().not_null().default("DASHBOARD"))
                    .col(ColumnDef::new(Alias::new("ticketId")).string().null().unique_key())
                    .col(ColumnDef::new(Alias::new("assigneeId")).string().null())
                    .col(ColumnDef::new(Alias::new("reviewAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("reviewRemindedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("staleRemindedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("lastActivityAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("deletedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("deletedById")).string().null())
                    .col(ColumnDef::new(Alias::new("deletedByName")).string().null())
                    .col(ColumnDef::new(Alias::new("purgeRequestedById")).string().null())
                    .col(ColumnDef::new(Alias::new("purgeRequestedByName")).string().null())
                    .col(ColumnDef::new(Alias::new("purgeRequestedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("purgeWarnedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("trackingCodeHash")).string().null().unique_key())
                    .col(ColumnDef::new(Alias::new("closedReason")).string().null())
                    .col(ColumnDef::new(Alias::new("followUpAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("followUpSentAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("networkReferentId")).string().null())
                    .col(ColumnDef::new(Alias::new("networkReferentGuildId")).string().null())
                    .col(ColumnDef::new(Alias::new("stage")).string().null())
                    .col(ColumnDef::new(Alias::new("tagIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("wellbeing_cases_guildId_fkey")
                    .from(Alias::new("wellbeing_cases"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("wellbeing_cases_guildId_status_idx")
                    .table(Alias::new("wellbeing_cases"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("wellbeing_cases_status_reviewAt_idx")
                    .table(Alias::new("wellbeing_cases"))
                    .col(Alias::new("status"))
                    .col(Alias::new("reviewAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("wellbeing_cases_guildId_deletedAt_idx")
                    .table(Alias::new("wellbeing_cases"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("deletedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("wellbeing_cases_status_followUpAt_idx")
                    .table(Alias::new("wellbeing_cases"))
                    .col(Alias::new("status"))
                    .col(Alias::new("followUpAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("wellbeing_cases_networkReferentId_idx")
                    .table(Alias::new("wellbeing_cases"))
                    .col(Alias::new("networkReferentId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("wellbeing_cases"))
                    .name("wellbeing_cases_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("wellbeing_cases_guildId_status_idx").table(Alias::new("wellbeing_cases")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("wellbeing_cases_status_reviewAt_idx").table(Alias::new("wellbeing_cases")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("wellbeing_cases_guildId_deletedAt_idx").table(Alias::new("wellbeing_cases")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("wellbeing_cases_status_followUpAt_idx").table(Alias::new("wellbeing_cases")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("wellbeing_cases_networkReferentId_idx").table(Alias::new("wellbeing_cases")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("wellbeing_cases"))
                .to_owned())
            .await?;
        Ok(())
}
}
