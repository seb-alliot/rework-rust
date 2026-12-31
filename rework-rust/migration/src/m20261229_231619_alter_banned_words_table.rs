// runique: from m20261227_211721_alter_banned_words_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_index(
                Index::create()
                    .name("banned_words_global_word_unique")
                    .table(Alias::new("banned_words"))
                    .col(Alias::new("word"))
                    .unique()
                    .and_where(Expr::col(Alias::new("guildId")).is_null())
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "banned_words",
            "banned_words_global_word_unique",
        )
        .await?;
        Ok(())
    }
}
