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
                    .table(Alias::new("welcome_thread_steps"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("order")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("content")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().null())
                    .col(ColumnDef::new(Alias::new("avatar_url")).string().null())
                    .col(ColumnDef::new(Alias::new("delay_ms")).integer().not_null().default(3000))
                    .col(ColumnDef::new(Alias::new("config_id")).string().not_null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("welcome_thread_steps_config_id_welcome_thread_configs_fkey")
                    .from(Alias::new("welcome_thread_steps"), Alias::new("config_id"))
                    .to(Alias::new("welcome_thread_configs"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_welcome_thread_steps_guild_id_order")
                    .table(Alias::new("welcome_thread_steps"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("order"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_welcome_thread_steps_config_id")
                    .table(Alias::new("welcome_thread_steps"))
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
                    .table(Alias::new("welcome_thread_steps"))
                    .name("welcome_thread_steps_config_id_welcome_thread_configs_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_welcome_thread_steps_guild_id_order").table(Alias::new("welcome_thread_steps")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_welcome_thread_steps_config_id").table(Alias::new("welcome_thread_steps")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("welcome_thread_steps"))
                .to_owned())
            .await?;
        Ok(())
}
}
