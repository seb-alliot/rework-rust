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
                    .table(Alias::new("ranked_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("rpPerXp")).double().not_null().default(0.35))
                    .col(ColumnDef::new(Alias::new("reactionRp")).integer().not_null().default(2))
                    .col(ColumnDef::new(Alias::new("reactionDailyCap")).integer().not_null().default(15))
                    .col(ColumnDef::new(Alias::new("dailyRpCap")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("streakEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("streakBonusPerDay")).double().not_null().default(0.05))
                    .col(ColumnDef::new(Alias::new("streakMaxBonus")).double().not_null().default(0.5))
                    .col(ColumnDef::new(Alias::new("streakGraceDays")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("streakWeeklyFreezes")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("streakMaxFreezes")).integer().not_null().default(2))
                    .col(ColumnDef::new(Alias::new("decayEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("decayGraceDays")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("decayRpPerDay")).integer().not_null().default(25))
                    .col(ColumnDef::new(Alias::new("decayPercentPerDay")).double().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("decayFloorTierKey")).string().null())
                    .col(ColumnDef::new(Alias::new("ladder")).json().null())
                    .col(ColumnDef::new(Alias::new("ladderTierCount")).integer().not_null().default(19))
                    .col(ColumnDef::new(Alias::new("ladderBaseRp")).integer().not_null().default(250))
                    .col(ColumnDef::new(Alias::new("ladderExponent")).double().not_null().default(1.35))
                    .col(ColumnDef::new(Alias::new("ladderDivisions")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("tierRolesEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("tierRolesExclusive")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("announceChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("announcePromotions")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("announceDemotions")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("announcePromotionMessage")).string().null())
                    .col(ColumnDef::new(Alias::new("announceDemotionMessage")).string().null())
                    .col(ColumnDef::new(Alias::new("globalLeaderboard")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("ranked_configs_guildId_fkey")
                    .from(Alias::new("ranked_configs"), Alias::new("guildId"))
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
                    .table(Alias::new("ranked_configs"))
                    .name("ranked_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("ranked_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
