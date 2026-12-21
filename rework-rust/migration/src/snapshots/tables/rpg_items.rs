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
                    .table(Alias::new("rpg_items"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().not_null())
                    .col(ColumnDef::new(Alias::new("emoji")).string().not_null().default("📦"))
                    .col(ColumnDef::new(Alias::new("type")).string().not_null())
                    .col(ColumnDef::new(Alias::new("atkBonus")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("defBonus")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("spdBonus")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("hpBonus")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("hpRestore")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("energyRestore")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("raidAssaultBonus")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("enchantId")).string().null())
                    .col(ColumnDef::new(Alias::new("enchantTier")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("rarity")).string().not_null().default("COMMON"))
                    .col(ColumnDef::new(Alias::new("levelRequired")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("levelXpReward")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("clanPointsReward")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("price")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("purchasable")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("blackMarketEligible")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("salvageable")).boolean().not_null().default(true))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_items_guildId_fkey")
                    .from(Alias::new("rpg_items"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_items_guildId_name_key")
                    .table(Alias::new("rpg_items"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("name"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_items_guildId_type_idx")
                    .table(Alias::new("rpg_items"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("type"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_items"))
                    .name("rpg_items_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_items_guildId_name_key").table(Alias::new("rpg_items")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_items_guildId_type_idx").table(Alias::new("rpg_items")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_items"))
                .to_owned())
            .await?;
        Ok(())
}
}
