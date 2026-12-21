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
                    .table(Alias::new("staff_evaluations"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("staffUserId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("evaluatorId")).string().null())
                    .col(ColumnDef::new(Alias::new("periodStart")).date_time().not_null())
                    .col(ColumnDef::new(Alias::new("periodEnd")).date_time().not_null())
                    .col(ColumnDef::new(Alias::new("totalMessages")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("totalVoiceMinutes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("sanctionsHandled")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("ticketsResolved")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("meetingsAttended")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("meetingsTotal")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("absenceDays")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("activityScore")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("moderationScore")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("presenceScore")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("overallScore")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("trend")).string().not_null().default("STABLE"))
                    .col(ColumnDef::new(Alias::new("trendDelta")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("managerNote")).string().null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("DRAFT"))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_evaluations_guildId_fkey")
                    .from(Alias::new("staff_evaluations"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_evaluations_guildId_staffUserId_idx")
                    .table(Alias::new("staff_evaluations"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("staffUserId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_evaluations_guildId_periodEnd_idx")
                    .table(Alias::new("staff_evaluations"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("periodEnd"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_evaluations"))
                    .name("staff_evaluations_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_evaluations_guildId_staffUserId_idx").table(Alias::new("staff_evaluations")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("staff_evaluations_guildId_periodEnd_idx").table(Alias::new("staff_evaluations")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_evaluations"))
                .to_owned())
            .await?;
        Ok(())
}
}
