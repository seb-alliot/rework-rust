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
                    .table(Alias::new("economy_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("rpgEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("guildsEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("shopEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("currencyName")).string().not_null().default("KotboCoins"))
                    .col(ColumnDef::new(Alias::new("currencyEmoji")).string().not_null().default("🪙"))
                    .col(ColumnDef::new(Alias::new("currencyIcon")).string().null())
                    .col(ColumnDef::new(Alias::new("dailyRewardMin")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("dailyRewardMax")).integer().not_null().default(150))
                    .col(ColumnDef::new(Alias::new("dailyCooldownHour")).integer().not_null().default(20))
                    .col(ColumnDef::new(Alias::new("workRewardMin")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("workRewardMax")).integer().not_null().default(99))
                    .col(ColumnDef::new(Alias::new("workLevelBonus")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("workCooldownMin")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("workXpReward")).integer().not_null().default(15))
                    .col(ColumnDef::new(Alias::new("adventureCooldownMin")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("maxEnergy")).integer().not_null().default(100))
                    .col(ColumnDef::new(Alias::new("energyRecoveryPerHour")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("fightCooldownSec")).integer().not_null().default(120))
                    .col(ColumnDef::new(Alias::new("bossCooldownMin")).integer().not_null().default(2))
                    .col(ColumnDef::new(Alias::new("huntEnergyPercent")).integer().not_null().default(150))
                    .col(ColumnDef::new(Alias::new("huntCooldownPercent")).integer().not_null().default(200))
                    .col(ColumnDef::new(Alias::new("arenaEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("arenaMinLevel")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("arenaEnergyCost")).integer().not_null().default(20))
                    .col(ColumnDef::new(Alias::new("arenaCooldownMin")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("reclassCost")).integer().not_null().default(2500))
                    .col(ColumnDef::new(Alias::new("respecCost")).integer().not_null().default(1500))
                    .col(ColumnDef::new(Alias::new("disenchantCost")).integer().not_null().default(750))
                    .col(ColumnDef::new(Alias::new("classUnlockLevel")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("statPointsPerLevel")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("dailyStreakEarlyStepPct")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("dailyStreakEarlyDays")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("dailyStreakLateStepPct")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("dailyStreakMaxBonusPct")).integer().not_null().default(100))
                    .col(ColumnDef::new(Alias::new("firstWinBonusPct")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("dungeonIdleTimeoutMin")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("dungeonsPerGuildMax")).integer().not_null().default(20))
                    .col(ColumnDef::new(Alias::new("raidEqualSharePct")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("fishWeightCommon")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("fishWeightUncommon")).integer().not_null().default(25))
                    .col(ColumnDef::new(Alias::new("fishWeightRare")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("fishWeightEpic")).integer().not_null().default(4))
                    .col(ColumnDef::new(Alias::new("fishWeightLegendary")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("campaignEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("campaignRewardPct")).integer().not_null().default(100))
                    .col(ColumnDef::new(Alias::new("campaignTargetPct")).integer().not_null().default(100))
                    .col(ColumnDef::new(Alias::new("villageEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("guildBuildingCostPct")).integer().not_null().default(100))
                    .col(ColumnDef::new(Alias::new("guildShopDiscountCapPct")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("guildForgeSuccessCapPct")).integer().not_null().default(15))
                    .col(ColumnDef::new(Alias::new("guildXpBonusCapPct")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("guildCoinBonusCapPct")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("firstKillAnnounce")).string().not_null().default("NONE"))
                    .col(ColumnDef::new(Alias::new("firstKillChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("maxBetAmount")).integer().not_null().default(1000))
                    .col(ColumnDef::new(Alias::new("maxDailyBets")).integer().not_null().default(20))
                    .col(ColumnDef::new(Alias::new("maxTransferAmount")).integer().not_null().default(5000))
                    .col(ColumnDef::new(Alias::new("transferCooldownMin")).integer().not_null().default(15))
                    .col(ColumnDef::new(Alias::new("marketplaceTaxPercent")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("blackMarketEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("blackMarketIntervalDays")).integer().not_null().default(7))
                    .col(ColumnDef::new(Alias::new("blackMarketDurationMin")).integer().not_null().default(120))
                    .col(ColumnDef::new(Alias::new("blackMarketOfferCount")).integer().not_null().default(4))
                    .col(ColumnDef::new(Alias::new("blackMarketMaxQuantity")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("blackMarketDiscountMin")).integer().not_null().default(20))
                    .col(ColumnDef::new(Alias::new("blackMarketDiscountMax")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("blackMarketAnnounce")).string().not_null().default("NONE"))
                    .col(ColumnDef::new(Alias::new("blackMarketChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("blackMarketRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("bossDifficulty")).string().not_null().default("NORMAL"))
                    .col(ColumnDef::new(Alias::new("monsterDifficulty")).string().not_null().default("NORMAL"))
                    .col(ColumnDef::new(Alias::new("shopDifficulty")).string().not_null().default("NORMAL"))
                    .col(ColumnDef::new(Alias::new("raidEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("raidAutoSchedule")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("raidTeamMode")).string().not_null().default("CLAN"))
                    .col(ColumnDef::new(Alias::new("raidBossName")).string().null())
                    .col(ColumnDef::new(Alias::new("raidHealthPerMember")).integer().not_null().default(920))
                    .col(ColumnDef::new(Alias::new("raidHealthFloor")).integer().not_null().default(1915))
                    .col(ColumnDef::new(Alias::new("raidHealthCap")).integer().not_null().default(46000))
                    .col(ColumnDef::new(Alias::new("raidAssaultsPerMember")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("raidBoughtAssaultsMax")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("raidConsolationShare")).integer().not_null().default(25))
                    .col(ColumnDef::new(Alias::new("raidEnergyCost")).integer().not_null().default(25))
                    .col(ColumnDef::new(Alias::new("raidWeekday")).integer().not_null().default(6))
                    .col(ColumnDef::new(Alias::new("raidHour")).integer().not_null().default(20))
                    .col(ColumnDef::new(Alias::new("raidDurationHours")).integer().not_null().default(24))
                    .col(ColumnDef::new(Alias::new("raidXpReward")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("raidCoinReward")).integer().not_null().default(45))
                    .col(ColumnDef::new(Alias::new("raidClanPoints")).integer().not_null().default(6))
                    .col(ColumnDef::new(Alias::new("raidAnnounce")).string().not_null().default("CHANNEL"))
                    .col(ColumnDef::new(Alias::new("raidChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("raidRoleId")).string().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("economy_configs_guildId_fkey")
                    .from(Alias::new("economy_configs"), Alias::new("guildId"))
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
                    .table(Alias::new("economy_configs"))
                    .name("economy_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("economy_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
