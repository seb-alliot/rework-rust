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
                    .table(Alias::new("fun_game_states"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("guildId"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("countingCurrent"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("countingLastUserId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("countingRecord"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("countingUpdatedAt"))
                            .date_time()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("countingStatusMessageId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("oneWordStoryLastUserId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("guessNumberTarget"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("wordChainLastWord"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("wordChainLastUserId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("emojiRiddleEmojis"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("emojiRiddleAnswer"))
                            .string()
                            .null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fun_game_states_guildId_fkey")
                            .from(Alias::new("fun_game_states"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("fun_game_states"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
