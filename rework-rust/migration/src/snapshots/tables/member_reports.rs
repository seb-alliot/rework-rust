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
                    .table(Alias::new("member_reports"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("reporterId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("targetId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("reason")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(ColumnDef::new(Alias::new("messageId")).string().null())
                    .col(ColumnDef::new(Alias::new("messageContent")).string().null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("PENDING"))
                    .col(ColumnDef::new(Alias::new("handledById")).string().null())
                    .col(ColumnDef::new(Alias::new("handledAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("category")).string().not_null().default("OTHER"))
                    .col(ColumnDef::new(Alias::new("urgent")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("incidentId")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("member_reports_guildId_fkey")
                    .from(Alias::new("member_reports"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("member_reports_incidentId_fkey")
                    .from(Alias::new("member_reports"), Alias::new("incidentId"))
                    .to(Alias::new("report_incidents"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_reports_guildId_status_createdAt_idx")
                    .table(Alias::new("member_reports"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_reports_guildId_targetId_idx")
                    .table(Alias::new("member_reports"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("targetId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_reports_guildId_reporterId_status_handledAt_idx")
                    .table(Alias::new("member_reports"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("reporterId"))
                    .col(Alias::new("status"))
                    .col(Alias::new("handledAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_reports_incidentId_idx")
                    .table(Alias::new("member_reports"))
                    .col(Alias::new("incidentId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("member_reports"))
                    .name("member_reports_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("member_reports"))
                    .name("member_reports_incidentId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("member_reports_guildId_status_createdAt_idx").table(Alias::new("member_reports")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_reports_guildId_targetId_idx").table(Alias::new("member_reports")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_reports_guildId_reporterId_status_handledAt_idx").table(Alias::new("member_reports")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_reports_incidentId_idx").table(Alias::new("member_reports")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("member_reports"))
                .to_owned())
            .await?;
        Ok(())
}
}
