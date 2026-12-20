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
                    .col(ColumnDef::new(Alias::new("message_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("giver_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("recipient_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("amount")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("birthday_gifts_message_id_birthday_announcements_fkey")
                    .from(Alias::new("birthday_gifts"), Alias::new("message_id"))
                    .to(Alias::new("birthday_announcements"), Alias::new("message_id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_birthday_gifts_message_id")
                    .table(Alias::new("birthday_gifts"))
                    .col(Alias::new("message_id"))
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
                    .name("birthday_gifts_message_id_birthday_announcements_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_birthday_gifts_message_id").table(Alias::new("birthday_gifts")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("birthday_gifts"))
                .to_owned())
            .await?;
        Ok(())
}
}
