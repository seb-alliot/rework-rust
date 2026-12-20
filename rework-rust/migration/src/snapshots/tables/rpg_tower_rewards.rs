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
                    .table(Alias::new("rpg_tower_rewards"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("emoji")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("price")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("floor")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("repeatable")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("title_id")).string().null())
                    .col(ColumnDef::new(Alias::new("role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("coins")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("xp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("clan_points")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("item_name")).string().null())
                    .col(ColumnDef::new(Alias::new("shards")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("stat")).string().null())
                    .col(ColumnDef::new(Alias::new("stat_amount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("max_energy")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("reclass_vouchers")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("max_purchases")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("limit_period")).string().not_null().default("NEVER"))
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_tower_rewards_guild_id_guilds_fkey")
                    .from(Alias::new("rpg_tower_rewards"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_tower_rewards_guild_id_kind")
                    .table(Alias::new("rpg_tower_rewards"))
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
                    .table(Alias::new("rpg_tower_rewards"))
                    .name("rpg_tower_rewards_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_tower_rewards_guild_id_kind").table(Alias::new("rpg_tower_rewards")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_tower_rewards"))
                .to_owned())
            .await?;
        Ok(())
}
}
