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
                    .table(Alias::new("rpg_market_sessions"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("opens_at")).timestamp_with_time_zone().not_null())
                    .col(ColumnDef::new(Alias::new("closes_at")).timestamp_with_time_zone().not_null())
                    .col(ColumnDef::new(Alias::new("announced_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_market_sessions_guild_id_guilds_fkey")
                    .from(Alias::new("rpg_market_sessions"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_market_sessions_guild_id_opens_at")
                    .table(Alias::new("rpg_market_sessions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("opens_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_market_sessions_guild_id_closes_at")
                    .table(Alias::new("rpg_market_sessions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("closes_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_market_sessions"))
                    .name("rpg_market_sessions_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_market_sessions_guild_id_opens_at").table(Alias::new("rpg_market_sessions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_market_sessions_guild_id_closes_at").table(Alias::new("rpg_market_sessions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_market_sessions"))
                .to_owned())
            .await?;
        Ok(())
}
}
