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
                    .table(Alias::new("ban_hygiene_records"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_tag")).string().null())
                    .col(ColumnDef::new(Alias::new("detected_deleted_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("notified_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("unbanned_at")).timestamp_with_time_zone().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("ban_hygiene_records_guild_id_guilds_fkey")
                    .from(Alias::new("ban_hygiene_records"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ban_hygiene_records_guild_id_user_id_uniq")
                    .table(Alias::new("ban_hygiene_records"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_ban_hygiene_records_guild_id_unbanned_at")
                    .table(Alias::new("ban_hygiene_records"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("unbanned_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("ban_hygiene_records"))
                    .name("ban_hygiene_records_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("ban_hygiene_records_guild_id_user_id_uniq").table(Alias::new("ban_hygiene_records")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_ban_hygiene_records_guild_id_unbanned_at").table(Alias::new("ban_hygiene_records")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("ban_hygiene_records"))
                .to_owned())
            .await?;
        Ok(())
}
}
