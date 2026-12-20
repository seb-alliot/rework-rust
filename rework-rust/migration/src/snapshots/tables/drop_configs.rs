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
                    .table(Alias::new("drop_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("items")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("interval_minutes")).integer().not_null().default(360))
                    .col(ColumnDef::new(Alias::new("activity_min_messages")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("activity_window_minutes")).integer().not_null().default(15))
                    .col(ColumnDef::new(Alias::new("first_enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("first_min_amount")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("first_max_amount")).integer().not_null().default(250))
                    .col(ColumnDef::new(Alias::new("race_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("race_winner_count")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("race_min_amount")).integer().not_null().default(25))
                    .col(ColumnDef::new(Alias::new("race_max_amount")).integer().not_null().default(125))
                    .col(ColumnDef::new(Alias::new("window_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("window_duration_minutes")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("window_min_amount")).integer().not_null().default(15))
                    .col(ColumnDef::new(Alias::new("window_max_amount")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("next_drop_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("drop_configs_guild_id_guilds_fkey")
                    .from(Alias::new("drop_configs"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("drop_configs_guild_id_kind_uniq")
                    .table(Alias::new("drop_configs"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("kind"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_drop_configs_enabled_next_drop_at")
                    .table(Alias::new("drop_configs"))
                    .col(Alias::new("enabled"))
                    .col(Alias::new("next_drop_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("drop_configs"))
                    .name("drop_configs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("drop_configs_guild_id_kind_uniq").table(Alias::new("drop_configs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_drop_configs_enabled_next_drop_at").table(Alias::new("drop_configs")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("drop_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
