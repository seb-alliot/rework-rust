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
                        ColumnDef::new(Alias::new("threadId"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("panelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("buttonId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("parentId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("ownerId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("trustedIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("bannedIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("announceMessageId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("closedAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("panel_threads_panelId_fkey")
                            .from(Alias::new("panel_threads"), Alias::new("panelId"))
                            .to(Alias::new("thread_panels"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("panel_threads_panelId_buttonId_ownerId_idx")
                    .table(Alias::new("panel_threads"))
                    .col(Alias::new("panelId"))
                    .col(Alias::new("buttonId"))
                    .col(Alias::new("ownerId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("panel_threads_guildId_idx")
                    .table(Alias::new("panel_threads"))
                    .col(Alias::new("guildId"))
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
