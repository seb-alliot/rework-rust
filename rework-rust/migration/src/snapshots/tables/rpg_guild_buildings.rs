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
                    .table(Alias::new("rpg_guild_buildings"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("rpgGuildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("buildingId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("level")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_guild_buildings_rpgGuildId_fkey")
                    .from(Alias::new("rpg_guild_buildings"), Alias::new("rpgGuildId"))
                    .to(Alias::new("rpg_guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_guild_buildings_rpgGuildId_buildingId_key")
                    .table(Alias::new("rpg_guild_buildings"))
                    .col(Alias::new("rpgGuildId"))
                    .col(Alias::new("buildingId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_guild_buildings_rpgGuildId_idx")
                    .table(Alias::new("rpg_guild_buildings"))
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
                    .table(Alias::new("rpg_guild_buildings"))
                    .name("rpg_guild_buildings_rpgGuildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_guild_buildings_rpgGuildId_buildingId_key").table(Alias::new("rpg_guild_buildings")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_guild_buildings_rpgGuildId_idx").table(Alias::new("rpg_guild_buildings")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_guild_buildings"))
                .to_owned())
            .await?;
        Ok(())
}
}
