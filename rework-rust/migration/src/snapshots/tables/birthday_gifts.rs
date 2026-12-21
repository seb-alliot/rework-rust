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
                    .table(Alias::new("birthday_gifts"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("messageId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("giverId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("recipientId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("amount")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("birthday_gifts_messageId_fkey")
                    .from(Alias::new("birthday_gifts"), Alias::new("messageId"))
                    .to(Alias::new("birthday_announcements"), Alias::new("messageId"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("birthday_gifts_messageId_idx")
                    .table(Alias::new("birthday_gifts"))
                    .col(Alias::new("messageId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("birthday_gifts"))
                    .name("birthday_gifts_messageId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("birthday_gifts_messageId_idx").table(Alias::new("birthday_gifts")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("birthday_gifts"))
                .to_owned())
            .await?;
        Ok(())
}
}
