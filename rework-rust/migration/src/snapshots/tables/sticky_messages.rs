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
                    .table(Alias::new("sticky_messages"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("content")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("embedEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("embedTitle")).string().null())
                    .col(ColumnDef::new(Alias::new("embedColor")).string().not_null().default("#5865F2"))
                    .col(ColumnDef::new(Alias::new("jsonEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("jsonPayload")).string().null())
                    .col(ColumnDef::new(Alias::new("webhookEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("webhookName")).string().null())
                    .col(ColumnDef::new(Alias::new("webhookAvatarUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("webhookId")).string().null())
                    .col(ColumnDef::new(Alias::new("webhookToken")).string().null())
                    .col(ColumnDef::new(Alias::new("messageThreshold")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("cooldownSeconds")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("idleRepostMinutes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("expiresAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("lastMessageId")).string().null())
                    .col(ColumnDef::new(Alias::new("lastPostedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("sticky_messages_guildId_fkey")
                    .from(Alias::new("sticky_messages"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("sticky_messages_guildId_channelId_key")
                    .table(Alias::new("sticky_messages"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("channelId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("sticky_messages_guildId_idx")
                    .table(Alias::new("sticky_messages"))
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
                    .table(Alias::new("sticky_messages"))
                    .name("sticky_messages_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("sticky_messages_guildId_channelId_key").table(Alias::new("sticky_messages")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("sticky_messages_guildId_idx").table(Alias::new("sticky_messages")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("sticky_messages"))
                .to_owned())
            .await?;
        Ok(())
}
}
