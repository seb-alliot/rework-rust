// runique: from m20261221_172249_create_fun_game_states_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("fun_game_states"))
                    .add_column(
                        ColumnDef::new(Alias::new("countingLastMessageId"))
                            .string()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("fun_game_states"))
                    .add_column(
                        ColumnDef::new(Alias::new("oneWordStoryText"))
                            .string()
                            .not_null()
                            .default(""),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("fun_game_states"))
                    .add_column(
                        ColumnDef::new(Alias::new("oneWordStoryAuthorIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("fun_game_states"))
                    .add_column(
                        ColumnDef::new(Alias::new("wordChainLength"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("fun_game_states"))
                    .add_column(
                        ColumnDef::new(Alias::new("wordChainRecord"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("fun_game_states"))
                    .add_column(
                        ColumnDef::new(Alias::new("emojiRiddleStartedAt"))
                            .date_time()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(
            manager,
            "fun_game_states",
            "emojiRiddleStartedAt",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "fun_game_states", "wordChainRecord")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "fun_game_states", "wordChainLength")
            .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "fun_game_states",
            "oneWordStoryAuthorIds",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "fun_game_states",
            "oneWordStoryText",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(
            manager,
            "fun_game_states",
            "countingLastMessageId",
        )
        .await?;
        Ok(())
    }
}
