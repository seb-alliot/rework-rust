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
                    .table(Alias::new("birthday_wishes"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("messageId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("wisherId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("birthday_wishes_messageId_fkey")
                    .from(Alias::new("birthday_wishes"), Alias::new("messageId"))
                    .to(Alias::new("birthday_announcements"), Alias::new("messageId"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("birthday_wishes_messageId_wisherId_key")
                    .table(Alias::new("birthday_wishes"))
                    .col(Alias::new("messageId"))
                    .col(Alias::new("wisherId"))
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
                    .table(Alias::new("birthday_wishes"))
                    .name("birthday_wishes_messageId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("birthday_wishes_messageId_wisherId_key").table(Alias::new("birthday_wishes")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("birthday_wishes"))
                .to_owned())
            .await?;
        Ok(())
}
}
