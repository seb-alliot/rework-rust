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
                    .table(Alias::new("rpg_monster_first_kills"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("monsterName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_monster_first_kills_guildId_userId_fkey")
                    .from(Alias::new("rpg_monster_first_kills"), Alias::new("guildId"))
                    .from_col(Alias::new("userId"))
                    .to(Alias::new("rpg_profiles"), Alias::new("guildId"))
                    .to_col(Alias::new("userId"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_monster_first_kills_guildId_monsterName_key")
                    .table(Alias::new("rpg_monster_first_kills"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("monsterName"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_monster_first_kills_guildId_userId")
                    .table(Alias::new("rpg_monster_first_kills"))
                    .col(Alias::new("guildId"))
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
                    .table(Alias::new("rpg_monster_first_kills"))
                    .name("rpg_monster_first_kills_guildId_userId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_monster_first_kills_guildId_monsterName_key").table(Alias::new("rpg_monster_first_kills")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_monster_first_kills_guildId_userId").table(Alias::new("rpg_monster_first_kills")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_monster_first_kills"))
                .to_owned())
            .await?;
        Ok(())
}
}
