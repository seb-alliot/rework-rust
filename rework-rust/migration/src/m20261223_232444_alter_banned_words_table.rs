// runique: from m20261221_172249_create_banned_words_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_index(
                Index::create()
                    .name("banned_words_guildId_word_key")
                    .table(Alias::new("banned_words"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("word"))
                    .unique()
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "banned_words",
            "banned_words_guildId_word_key",
        )
        .await?;
        Ok(())
    }
}
