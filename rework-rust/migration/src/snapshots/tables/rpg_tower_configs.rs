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
                    .table(Alias::new("rpg_tower_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("name")).string().not_null().default("La Tour"))
                    .col(ColumnDef::new(Alias::new("emoji")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("description")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("entryMode")).string().not_null().default("COMPRESSED"))
                    .col(ColumnDef::new(Alias::new("inheritCapPercent")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("titleCapPercent")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("floorGrowthPercent")).integer().not_null().default(8))
                    .col(ColumnDef::new(Alias::new("bossEvery")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("blessingEvery")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("maxBlessings")).integer().not_null().default(6))
                    .col(ColumnDef::new(Alias::new("shardsPerFloor")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("shardsPerRoom")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("deathShardPercent")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("leaveShardPercent")).integer().not_null().default(80))
                    .col(ColumnDef::new(Alias::new("weeklyShardCap")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("idleTimeoutMinutes")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("currencyName")).string().not_null().default("Éclats de Tour"))
                    .col(ColumnDef::new(Alias::new("currencyEmoji")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("upgrades")).json().null())
                    .col(ColumnDef::new(Alias::new("merchant")).json().null())
                    .col(ColumnDef::new(Alias::new("layoutEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("layouts")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("floorsAfter")).string().not_null().default("GENERATE"))
                    .col(ColumnDef::new(Alias::new("generatedFog")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("layout")).json().null())
                    .col(ColumnDef::new(Alias::new("floorsUpdatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("skillPrice")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("fountainGold")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("dailyEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("dailyPaidKey")).string().null())
                    .col(ColumnDef::new(Alias::new("announceChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("seasonStartedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_tower_configs_guildId_fkey")
                    .from(Alias::new("rpg_tower_configs"), Alias::new("guildId"))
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
                    .table(Alias::new("rpg_tower_configs"))
                    .name("rpg_tower_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_tower_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
