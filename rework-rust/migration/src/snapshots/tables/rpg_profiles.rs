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
                    .table(Alias::new("rpg_profiles"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("balance")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("lastDaily")).date_time().null())
                    .col(ColumnDef::new(Alias::new("dailyStreak")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("lastWork")).date_time().null())
                    .col(ColumnDef::new(Alias::new("level")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("xp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("health")).integer().not_null().default(100))
                    .col(ColumnDef::new(Alias::new("maxHealth")).integer().not_null().default(100))
                    .col(ColumnDef::new(Alias::new("energy")).integer().not_null().default(100))
                    .col(ColumnDef::new(Alias::new("bonusMaxEnergy")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("reclassVouchers")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("attack")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("defense")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("speed")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("className")).string().null())
                    .col(ColumnDef::new(Alias::new("statPoints")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("skillPoints")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("weaponId")).string().null())
                    .col(ColumnDef::new(Alias::new("armorId")).string().null())
                    .col(ColumnDef::new(Alias::new("accessoryId")).string().null())
                    .col(ColumnDef::new(Alias::new("accessory2Id")).string().null())
                    .col(ColumnDef::new(Alias::new("accessory3Id")).string().null())
                    .col(ColumnDef::new(Alias::new("potionId")).string().null())
                    .col(ColumnDef::new(Alias::new("totalMonstersKilled")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("totalBossesKilled")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("totalFishCaught")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("lastFish")).date_time().null())
                    .col(ColumnDef::new(Alias::new("lastBattle")).date_time().null())
                    .col(ColumnDef::new(Alias::new("lastBossBattle")).date_time().null())
                    .col(ColumnDef::new(Alias::new("favoriteItemIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("marketDmEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("trackedMonsterId")).string().null())
                    .col(ColumnDef::new(Alias::new("activeTitleId")).string().null())
                    .col(ColumnDef::new(Alias::new("heroCape")).string().null())
                    .col(ColumnDef::new(Alias::new("heroCrest")).string().null())
                    .col(ColumnDef::new(Alias::new("heroHeadgear")).string().null())
                    .col(ColumnDef::new(Alias::new("isTraveling")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("travelDestination")).string().null())
                    .col(ColumnDef::new(Alias::new("travelDurationMin")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("travelStartedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("lastEventAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("lastTravelEndedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("lastEnergyTick")).date_time().null())
                    .col(ColumnDef::new(Alias::new("dailyBetCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("dailyBetWindowStart")).date_time().null())
                    .col(ColumnDef::new(Alias::new("lastTransferAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("rpgGuildId")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_profiles_activeTitleId_fkey")
                    .from(Alias::new("rpg_profiles"), Alias::new("activeTitleId"))
                    .to(Alias::new("rpg_titles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_profiles_rpgGuildId_fkey")
                    .from(Alias::new("rpg_profiles"), Alias::new("rpgGuildId"))
                    .to(Alias::new("rpg_guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_profiles_guildId_fkey")
                    .from(Alias::new("rpg_profiles"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_profiles_guildId_userId_key")
                    .table(Alias::new("rpg_profiles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_profiles_guildId_balance_idx")
                    .table(Alias::new("rpg_profiles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("balance"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_profiles_guildId_level_xp_idx")
                    .table(Alias::new("rpg_profiles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("level"))
                    .col(Alias::new("xp"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_profiles_activeTitleId")
                    .table(Alias::new("rpg_profiles"))
                    .col(Alias::new("activeTitleId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_profiles_rpgGuildId")
                    .table(Alias::new("rpg_profiles"))
                    .col(Alias::new("rpgGuildId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_profiles"))
                    .name("rpg_profiles_activeTitleId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_profiles"))
                    .name("rpg_profiles_rpgGuildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_profiles"))
                    .name("rpg_profiles_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_profiles_guildId_userId_key").table(Alias::new("rpg_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_profiles_guildId_balance_idx").table(Alias::new("rpg_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_profiles_guildId_level_xp_idx").table(Alias::new("rpg_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_profiles_activeTitleId").table(Alias::new("rpg_profiles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_profiles_rpgGuildId").table(Alias::new("rpg_profiles")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_profiles"))
                .to_owned())
            .await?;
        Ok(())
}
}
