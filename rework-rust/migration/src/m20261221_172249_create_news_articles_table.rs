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
                    .table(Alias::new("news_articles"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(ColumnDef::new(Alias::new("content")).string().not_null())
                    .col(ColumnDef::new(Alias::new("summary")).string().null())
                    .col(ColumnDef::new(Alias::new("imageUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("authorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("authorName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("authorAvatar")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("isGlobal"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("category"))
                            .string()
                            .not_null()
                            .default("Mise à jour"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("subcategory"))
                            .string()
                            .not_null()
                            .default(""),
                    )
                    .col(
                        ColumnDef::new(Alias::new("published"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("publishedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updatedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("news_articles_guildId_fkey")
                            .from(Alias::new("news_articles"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("news_articles_guildId_publishedAt_idx")
                    .table(Alias::new("news_articles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("publishedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("news_articles_isGlobal_publishedAt_idx")
                    .table(Alias::new("news_articles"))
                    .col(Alias::new("isGlobal"))
                    .col(Alias::new("publishedAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("news_articles")).to_owned())
            .await?;
        Ok(())
    }
}
