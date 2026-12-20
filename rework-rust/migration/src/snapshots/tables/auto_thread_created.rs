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
                    .table(Alias::new("auto_thread_created"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("thread_id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("config_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("author_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("auto_thread_created_config_id_auto_thread_configs_fkey")
                    .from(Alias::new("auto_thread_created"), Alias::new("config_id"))
                    .to(Alias::new("auto_thread_configs"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_auto_thread_created_guild_id")
                    .table(Alias::new("auto_thread_created"))
                    .col(Alias::new("guild_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_auto_thread_created_config_id")
                    .table(Alias::new("auto_thread_created"))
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
                    .table(Alias::new("auto_thread_created"))
                    .name("auto_thread_created_config_id_auto_thread_configs_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_auto_thread_created_guild_id").table(Alias::new("auto_thread_created")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_auto_thread_created_config_id").table(Alias::new("auto_thread_created")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("auto_thread_created"))
                .to_owned())
            .await?;
        Ok(())
}
}
