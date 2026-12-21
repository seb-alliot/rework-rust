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
                    .table(Alias::new("site_forum_posts"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("topicId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("authorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("authorName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("authorAvatar")).string().null())
                    .col(ColumnDef::new(Alias::new("content")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("attachments"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("messageId"))
                            .string()
                            .null()
                            .unique_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("source"))
                            .string()
                            .not_null()
                            .default("site"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(ColumnDef::new(Alias::new("editedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("deletedAt")).date_time().null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("site_forum_posts_topicId_fkey")
                            .from(Alias::new("site_forum_posts"), Alias::new("topicId"))
                            .to(Alias::new("site_forum_topics"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("site_forum_posts_topicId_createdAt_idx")
                    .table(Alias::new("site_forum_posts"))
                    .col(Alias::new("topicId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("site_forum_posts_guildId_createdAt_idx")
                    .table(Alias::new("site_forum_posts"))
                    .col(Alias::new("guildId"))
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
                    .table(Alias::new("site_forum_posts"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
