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
                    .table(Alias::new("ranked_members"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("rp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("peakRp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("tierKey")).string().not_null().default("BRONZE_1"))
                    .col(ColumnDef::new(Alias::new("previousTierKey")).string().null())
                    .col(ColumnDef::new(Alias::new("peakTierKey")).string().null())
                    .col(ColumnDef::new(Alias::new("streakDays")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("bestStreak")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("lastActiveDate")).string().null())
                    .col(ColumnDef::new(Alias::new("streakFreezes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("dailyRp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("dailyRpDate")).string().null())
                    .col(ColumnDef::new(Alias::new("dailyReactions")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("lastDecayDate")).string().null())
                    .col(ColumnDef::new(Alias::new("totalRpEarned")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("globalOptOut")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("ranked_members_guildId_fkey")
                    .from(Alias::new("ranked_members"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ranked_members_guildId_userId_key")
                    .table(Alias::new("ranked_members"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ranked_members_guildId_rp_idx")
                    .table(Alias::new("ranked_members"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("rp"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ranked_members_guildId_streakDays_idx")
                    .table(Alias::new("ranked_members"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("streakDays"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ranked_members_userId_idx")
                    .table(Alias::new("ranked_members"))
                    .col(Alias::new("userId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("ranked_members"))
                    .name("ranked_members_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("ranked_members_guildId_userId_key").table(Alias::new("ranked_members")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("ranked_members_guildId_rp_idx").table(Alias::new("ranked_members")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("ranked_members_guildId_streakDays_idx").table(Alias::new("ranked_members")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("ranked_members_userId_idx").table(Alias::new("ranked_members")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("ranked_members"))
                .to_owned())
            .await?;
        Ok(())
}
}
