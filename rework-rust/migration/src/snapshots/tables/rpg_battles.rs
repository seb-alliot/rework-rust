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
                    .table(Alias::new("rpg_battles"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("monsterId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("monsterName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("won")).boolean().not_null())
                    .col(ColumnDef::new(Alias::new("damageDealt")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("damageTaken")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("xpEarned")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("coinsEarned")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("itemDropped")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_battles_guildId_fkey")
                    .from(Alias::new("rpg_battles"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_battles_guildId_userId_fkey")
                    .from(Alias::new("rpg_battles"), Alias::new("guildId"))
                    .from_col(Alias::new("userId"))
                    .to(Alias::new("rpg_profiles"), Alias::new("guildId"))
                    .to_col(Alias::new("userId"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_battles_monsterId_fkey")
                    .from(Alias::new("rpg_battles"), Alias::new("monsterId"))
                    .to(Alias::new("rpg_monsters"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_battles_guildId_userId_idx")
                    .table(Alias::new("rpg_battles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_battles_guildId_createdAt_idx")
                    .table(Alias::new("rpg_battles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_battles_monsterId")
                    .table(Alias::new("rpg_battles"))
                    .col(Alias::new("monsterId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_battles"))
                    .name("rpg_battles_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_battles"))
                    .name("rpg_battles_guildId_userId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_battles"))
                    .name("rpg_battles_monsterId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_battles_guildId_userId_idx").table(Alias::new("rpg_battles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_battles_guildId_createdAt_idx").table(Alias::new("rpg_battles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_battles_monsterId").table(Alias::new("rpg_battles")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_battles"))
                .to_owned())
            .await?;
        Ok(())
}
}
