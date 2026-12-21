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
                    .col(ColumnDef::new(Alias::new("threadId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("configId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("authorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("auto_thread_created_configId_fkey")
                    .from(Alias::new("auto_thread_created"), Alias::new("configId"))
                    .to(Alias::new("auto_thread_configs"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("auto_thread_created_guildId_idx")
                    .table(Alias::new("auto_thread_created"))
                    .col(Alias::new("guildId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("auto_thread_created_configId_idx")
                    .table(Alias::new("auto_thread_created"))
                    .col(Alias::new("configId"))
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
                    .name("auto_thread_created_configId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("auto_thread_created_guildId_idx").table(Alias::new("auto_thread_created")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("auto_thread_created_configId_idx").table(Alias::new("auto_thread_created")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("auto_thread_created"))
                .to_owned())
            .await?;
        Ok(())
}
}
