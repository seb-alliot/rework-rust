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
                    .table(Alias::new("rpg_clan_tower_rooms"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("event_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("clan_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("floor")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("layout_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("room_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("conquered_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_clan_tower_rooms_event_id_rpg_clan_tower_events_fkey")
                    .from(Alias::new("rpg_clan_tower_rooms"), Alias::new("event_id"))
                    .to(Alias::new("rpg_clan_tower_events"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_clan_tower_rooms_key")
                    .table(Alias::new("rpg_clan_tower_rooms"))
                    .col(Alias::new("event_id"))
                    .col(Alias::new("clan_id"))
                    .col(Alias::new("floor"))
                    .col(Alias::new("layout_key"))
                    .col(Alias::new("room_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_clan_tower_rooms_event_id_clan_id_floor")
                    .table(Alias::new("rpg_clan_tower_rooms"))
                    .col(Alias::new("event_id"))
                    .col(Alias::new("clan_id"))
                    .col(Alias::new("floor"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_clan_tower_rooms"))
                    .name("rpg_clan_tower_rooms_event_id_rpg_clan_tower_events_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_clan_tower_rooms_key").table(Alias::new("rpg_clan_tower_rooms")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_clan_tower_rooms_event_id_clan_id_floor").table(Alias::new("rpg_clan_tower_rooms")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_clan_tower_rooms"))
                .to_owned())
            .await?;
        Ok(())
}
}
