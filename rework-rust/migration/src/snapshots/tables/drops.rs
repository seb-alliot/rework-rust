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
                    .table(Alias::new("drops"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("config_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(ColumnDef::new(Alias::new("item_id")).string().null())
                    .col(ColumnDef::new(Alias::new("mode")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("message_id")).string().null())
                    .col(ColumnDef::new(Alias::new("amount")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("jackpot")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("max_claims")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("claim_count")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("expires_at")).timestamp_with_time_zone().not_null())
                    .col(ColumnDef::new(Alias::new("closed_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("delete_after_minutes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("drops_guild_id_guilds_fkey")
                    .from(Alias::new("drops"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("drops_config_id_drop_configs_fkey")
                    .from(Alias::new("drops"), Alias::new("config_id"))
                    .to(Alias::new("drop_configs"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_drops_closed_at_expires_at")
                    .table(Alias::new("drops"))
                    .col(Alias::new("closed_at"))
                    .col(Alias::new("expires_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_drops_guild_id_created_at")
                    .table(Alias::new("drops"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_drops_config_id")
                    .table(Alias::new("drops"))
                    .col(Alias::new("config_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("drops"))
                    .name("drops_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("drops"))
                    .name("drops_config_id_drop_configs_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_drops_closed_at_expires_at").table(Alias::new("drops")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_drops_guild_id_created_at").table(Alias::new("drops")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_drops_config_id").table(Alias::new("drops")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("drops"))
                .to_owned())
            .await?;
        Ok(())
}
}
