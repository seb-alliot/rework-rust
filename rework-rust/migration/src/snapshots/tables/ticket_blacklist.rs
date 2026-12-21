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
                    .table(Alias::new("ticket_blacklist"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("username")).string().null())
                    .col(ColumnDef::new(Alias::new("reason")).string().null())
                    .col(ColumnDef::new(Alias::new("addedByUserId")).string().null())
                    .col(ColumnDef::new(Alias::new("addedByTag")).string().null())
                    .col(ColumnDef::new(Alias::new("allowReopen")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("expiresAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("ticket_blacklist_guildId_fkey")
                    .from(Alias::new("ticket_blacklist"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ticket_blacklist_guildId_userId_key")
                    .table(Alias::new("ticket_blacklist"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ticket_blacklist_guildId_createdAt_idx")
                    .table(Alias::new("ticket_blacklist"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("ticket_blacklist"))
                    .name("ticket_blacklist_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("ticket_blacklist_guildId_userId_key").table(Alias::new("ticket_blacklist")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("ticket_blacklist_guildId_createdAt_idx").table(Alias::new("ticket_blacklist")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("ticket_blacklist"))
                .to_owned())
            .await?;
        Ok(())
}
}
