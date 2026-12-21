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
                    .table(Alias::new("ticket_web_messages"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("ticketId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("authorId")).string().null())
                    .col(ColumnDef::new(Alias::new("authorName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("authorEmail")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("isStaff"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("source"))
                            .string()
                            .not_null()
                            .default("WEB"),
                    )
                    .col(ColumnDef::new(Alias::new("content")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("ticket_web_messages_ticketId_fkey")
                            .from(Alias::new("ticket_web_messages"), Alias::new("ticketId"))
                            .to(Alias::new("tickets"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ticket_web_messages_ticketId_createdAt_idx")
                    .table(Alias::new("ticket_web_messages"))
                    .col(Alias::new("ticketId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("ticket_web_messages"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
