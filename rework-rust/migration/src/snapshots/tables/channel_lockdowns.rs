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
                    .table(Alias::new("channel_lockdowns"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("everyone_was")).json().not_null())
                    .col(ColumnDef::new(Alias::new("bot_was")).json().null())
                    .col(ColumnDef::new(Alias::new("reason")).string().null())
                    .col(ColumnDef::new(Alias::new("locked_by_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("locked_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("channel_lockdowns_guild_id_guilds_fkey")
                    .from(Alias::new("channel_lockdowns"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_lockdowns_guild_id_channel_id_uniq")
                    .table(Alias::new("channel_lockdowns"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("channel_id"))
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
                    .table(Alias::new("channel_lockdowns"))
                    .name("channel_lockdowns_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("channel_lockdowns_guild_id_channel_id_uniq").table(Alias::new("channel_lockdowns")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("channel_lockdowns"))
                .to_owned())
            .await?;
        Ok(())
}
}
