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
                    .table(Alias::new("rpg_clan_tower_conquests"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("eventId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("clanId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("floor")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("conqueredAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_clan_tower_conquests_eventId_fkey")
                    .from(Alias::new("rpg_clan_tower_conquests"), Alias::new("eventId"))
                    .to(Alias::new("rpg_clan_tower_events"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_clan_tower_conquests_eventId_clanId_floor_key")
                    .table(Alias::new("rpg_clan_tower_conquests"))
                    .col(Alias::new("eventId"))
                    .col(Alias::new("clanId"))
                    .col(Alias::new("floor"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_clan_tower_conquests_eventId_clanId_idx")
                    .table(Alias::new("rpg_clan_tower_conquests"))
                    .col(Alias::new("eventId"))
                    .col(Alias::new("clanId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_clan_tower_conquests"))
                    .name("rpg_clan_tower_conquests_eventId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_clan_tower_conquests_eventId_clanId_floor_key").table(Alias::new("rpg_clan_tower_conquests")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_clan_tower_conquests_eventId_clanId_idx").table(Alias::new("rpg_clan_tower_conquests")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_clan_tower_conquests"))
                .to_owned())
            .await?;
        Ok(())
}
}
