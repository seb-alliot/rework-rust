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
                    .table(Alias::new("pulse_snapshots"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("dateKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("score")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("activityScore")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("moderationScore")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("growthScore")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("engagementScore")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("healthScore")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("totalMessages")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("totalVoiceMinutes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("activeMembers")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("totalMembers")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("membersJoined")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("membersLeft")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("sanctionsCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("ticketsResolved")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("ticketsOpen")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("channelsHealthy")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("channelsUnhealthy")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("trend")).string().not_null().default("STABLE"))
                    .col(ColumnDef::new(Alias::new("trendDelta")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("alerts")).json().null())
                    .col(ColumnDef::new(Alias::new("modelVersion")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("pulse_snapshots_guildId_fkey")
                    .from(Alias::new("pulse_snapshots"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("pulse_snapshots_guildId_dateKey_key")
                    .table(Alias::new("pulse_snapshots"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("dateKey"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("pulse_snapshots_dateKey_totalMembers_idx")
                    .table(Alias::new("pulse_snapshots"))
                    .col(Alias::new("dateKey"))
                    .col(Alias::new("totalMembers"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("pulse_snapshots"))
                    .name("pulse_snapshots_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("pulse_snapshots_guildId_dateKey_key").table(Alias::new("pulse_snapshots")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("pulse_snapshots_dateKey_totalMembers_idx").table(Alias::new("pulse_snapshots")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("pulse_snapshots"))
                .to_owned())
            .await?;
        Ok(())
}
}
