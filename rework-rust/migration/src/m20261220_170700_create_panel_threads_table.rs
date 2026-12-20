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
                    .table(Alias::new("panel_threads"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("thread_id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("panel_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("button_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("parent_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("owner_id")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("trusted_ids"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("banned_ids"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("announce_message_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("closed_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("panel_threads_panel_id_thread_panels_fkey")
                            .from(Alias::new("panel_threads"), Alias::new("panel_id"))
                            .to(Alias::new("thread_panels"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_panel_threads_panel_id_button_id_owner_id")
                    .table(Alias::new("panel_threads"))
                    .col(Alias::new("panel_id"))
                    .col(Alias::new("button_id"))
                    .col(Alias::new("owner_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_panel_threads_guild_id")
                    .table(Alias::new("panel_threads"))
                    .col(Alias::new("guild_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("panel_threads")).to_owned())
            .await?;
        Ok(())
    }
}
