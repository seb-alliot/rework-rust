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
                    .table(Alias::new("rpg_clan_tower_events"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("startsAt")).date_time().not_null())
                    .col(ColumnDef::new(Alias::new("endsAt")).date_time().not_null())
                    .col(ColumnDef::new(Alias::new("seed")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("OPEN"))
                    .col(ColumnDef::new(Alias::new("announcedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("closedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("results")).json().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_clan_tower_events_guildId_fkey")
                    .from(Alias::new("rpg_clan_tower_events"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_clan_tower_events_guildId_startsAt_key")
                    .table(Alias::new("rpg_clan_tower_events"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("startsAt"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_clan_tower_events_guildId_status_idx")
                    .table(Alias::new("rpg_clan_tower_events"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_clan_tower_events"))
                    .name("rpg_clan_tower_events_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_clan_tower_events_guildId_startsAt_key").table(Alias::new("rpg_clan_tower_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_clan_tower_events_guildId_status_idx").table(Alias::new("rpg_clan_tower_events")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_clan_tower_events"))
                .to_owned())
            .await?;
        Ok(())
}
}
