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
                    .table(Alias::new("birthday_announcements"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("messageId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userIds")).array(ColumnType::Text).null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("birthday_announcements_guildId_fkey")
                    .from(Alias::new("birthday_announcements"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("birthday_announcements_createdAt_idx")
                    .table(Alias::new("birthday_announcements"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_birthday_announcements_guildId")
                    .table(Alias::new("birthday_announcements"))
                    .col(Alias::new("guildId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("birthday_announcements"))
                    .name("birthday_announcements_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("birthday_announcements_createdAt_idx").table(Alias::new("birthday_announcements")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_birthday_announcements_guildId").table(Alias::new("birthday_announcements")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("birthday_announcements"))
                .to_owned())
            .await?;
        Ok(())
}
}
