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
                    .table(Alias::new("message_logs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("messageId")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("authorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("authorName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("authorAvatar")).string().null())
                    .col(ColumnDef::new(Alias::new("isBot")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("content")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("attachments")).json().null())
                    .col(ColumnDef::new(Alias::new("embedCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("hasAttachment")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("mentionedUserIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("repliedToAuthorId")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null())
                    .col(ColumnDef::new(Alias::new("editedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("deletedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("loggedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        runique_cli::migration::runtime::create_extension(manager, "pg_trgm").await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("message_logs_guildId_fkey")
                    .from(Alias::new("message_logs"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("message_logs_guildId_createdAt_idx")
                    .table(Alias::new("message_logs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("message_logs_guildId_channelId_idx")
                    .table(Alias::new("message_logs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("channelId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("message_logs_guildId_authorId_createdAt_idx")
                    .table(Alias::new("message_logs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("authorId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("message_logs_guildId_deletedAt_idx")
                    .table(Alias::new("message_logs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("deletedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("message_logs_guildId_repliedToAuthorId_idx")
                    .table(Alias::new("message_logs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("repliedToAuthorId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("message_logs_content_trgm_idx")
                    .table(Alias::new("message_logs"))
                    .index_type(IndexType::Custom(Alias::new("gin").into_iden()))
                    .col(IndexColumn::from(Alias::new("content")).with_operator_class(Alias::new("gin_trgm_ops")))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("message_logs"))
                    .name("message_logs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("message_logs_guildId_createdAt_idx").table(Alias::new("message_logs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("message_logs_guildId_channelId_idx").table(Alias::new("message_logs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("message_logs_guildId_authorId_createdAt_idx").table(Alias::new("message_logs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("message_logs_guildId_deletedAt_idx").table(Alias::new("message_logs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("message_logs_guildId_repliedToAuthorId_idx").table(Alias::new("message_logs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("message_logs_content_trgm_idx").table(Alias::new("message_logs")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("message_logs"))
                .to_owned())
            .await?;
        Ok(())
}
}
