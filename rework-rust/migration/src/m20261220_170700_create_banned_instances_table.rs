// runique: from none
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("banned_instances"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("bot_client_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("machine_fingerprint"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("reason")).string().null())
                    .col(ColumnDef::new(Alias::new("mode")).string().not_null())
                    .col(ColumnDef::new(Alias::new("banned_by")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("unbanned_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("unbanned_by")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_banned_instances_bot_client_id")
                    .table(Alias::new("banned_instances"))
                    .col(Alias::new("bot_client_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_banned_instances_machine_fingerprint")
                    .table(Alias::new("banned_instances"))
                    .col(Alias::new("machine_fingerprint"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_banned_instances_unbanned_at")
                    .table(Alias::new("banned_instances"))
                    .col(Alias::new("unbanned_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("banned_instances"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
