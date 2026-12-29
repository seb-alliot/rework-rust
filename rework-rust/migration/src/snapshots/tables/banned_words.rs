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
                    .table(Alias::new("banned_words"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().null())
                    .col(ColumnDef::new(Alias::new("word")).string().not_null())
                    .col(ColumnDef::new(Alias::new("category")).string().not_null().default("custom"))
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("banned_words_guildId_fkey")
                    .from(Alias::new("banned_words"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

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

        manager
            .create_index(
                Index::create()
                    .name("banned_words_guildId_enabled_idx")
                    .table(Alias::new("banned_words"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("enabled"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("banned_words"))
                    .name("banned_words_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("banned_words_guildId_word_key").table(Alias::new("banned_words")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("banned_words_global_word_unique").table(Alias::new("banned_words")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("banned_words_guildId_enabled_idx").table(Alias::new("banned_words")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("banned_words"))
                .to_owned())
            .await?;
        Ok(())
}
}
