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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().not_null())
                    .col(ColumnDef::new(Alias::new("emoji")).string().not_null().default("📦"))
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(ColumnDef::new(Alias::new("atk_bonus")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("def_bonus")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("spd_bonus")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("hp_bonus")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("hp_restore")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("energy_restore")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("raid_assault_bonus")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("enchant_id")).string().null())
                    .col(ColumnDef::new(Alias::new("enchant_tier")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("rarity")).string().not_null().default("COMMON"))
                    .col(ColumnDef::new(Alias::new("level_required")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("level_xp_reward")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("clan_points_reward")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("price")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("purchasable")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("black_market_eligible")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("salvageable")).boolean().not_null().default(true))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_items_guild_id_guilds_fkey")
                    .from(Alias::new("rpg_items"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_items_guild_id_name_uniq")
                    .table(Alias::new("rpg_items"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("name"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_items_guild_id_kind")
                    .table(Alias::new("rpg_items"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("kind"))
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
                    .name("rpg_items_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_items_guild_id_name_uniq").table(Alias::new("rpg_items")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_items_guild_id_kind").table(Alias::new("rpg_items")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_items"))
                .to_owned())
            .await?;
        Ok(())
}
}
