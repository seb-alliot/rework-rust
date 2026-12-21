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
                    .table(Alias::new("rpg_raid_teams"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("raidId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("teamKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("teamName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("memberCount")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("totalHealth")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("remainingHealth")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("defeatedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("rewardedAt")).date_time().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_raid_teams_raidId_fkey")
                    .from(Alias::new("rpg_raid_teams"), Alias::new("raidId"))
                    .to(Alias::new("rpg_raids"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_raid_teams_raidId_teamKey_key")
                    .table(Alias::new("rpg_raid_teams"))
                    .col(Alias::new("raidId"))
                    .col(Alias::new("teamKey"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_raid_teams"))
                    .name("rpg_raid_teams_raidId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_raid_teams_raidId_teamKey_key").table(Alias::new("rpg_raid_teams")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_raid_teams"))
                .to_owned())
            .await?;
        Ok(())
}
}
