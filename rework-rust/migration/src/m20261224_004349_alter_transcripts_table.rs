// runique: from m20261221_172249_create_transcripts_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("transcripts"))
                    .add_column(
                        ColumnDef::new(Alias::new("kind"))
                            .string()
                            .not_null()
                            .default("messages"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("transcripts"))
                    .add_column(ColumnDef::new(Alias::new("sourceId")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("transcripts"))
                    .add_column(ColumnDef::new(Alias::new("title")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("transcripts"))
                    .add_column(ColumnDef::new(Alias::new("notes")).json().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("transcripts"))
                    .add_column(ColumnDef::new(Alias::new("createdById")).string().null())
                    .to_owned(),
            )
            .await?;

        if manager.get_connection().get_database_backend() != sea_orm::DbBackend::Sqlite {
            manager
                .alter_table(
                    Table::alter()
                        .table(Alias::new("transcripts"))
                        .add_column(
                            ColumnDef::new(Alias::new("updatedAt"))
                                .date_time()
                                .not_null()
                                .default(Expr::current_timestamp()),
                        )
                        .to_owned(),
                )
                .await?;
        } else {
            manager
                .alter_table(
                    Table::alter()
                        .table(Alias::new("transcripts"))
                        .add_column(ColumnDef::new(Alias::new("updatedAt")).date_time().null())
                        .to_owned(),
                )
                .await?;
            manager
                .get_connection()
                .execute(
                    &Query::update()
                        .table(Alias::new("transcripts"))
                        .value(Alias::new("updatedAt"), Expr::current_timestamp())
                        .to_owned(),
                )
                .await?;
        }
        runique_cli::migration::runtime::rebuild_table(
            manager,
            "transcripts",
            vec![
                ColumnDef::new(Alias::new("updatedAt"))
                    .date_time()
                    .not_null()
                    .default(Expr::current_timestamp())
                    .to_owned(),
            ],
        )
        .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("transcripts"))
                    .add_column(
                        ColumnDef::new(Alias::new("revision"))
                            .integer()
                            .not_null()
                            .default(1),
                    )
                    .to_owned(),
            )
            .await?;

        if manager.get_connection().get_database_backend() != sea_orm::DbBackend::Sqlite {
            manager
                .alter_table(
                    Table::alter()
                        .table(Alias::new("transcripts"))
                        .add_column(
                            ColumnDef::new(Alias::new("shareToken"))
                                .string()
                                .null()
                                .unique_key(),
                        )
                        .to_owned(),
                )
                .await?;
        } else {
            manager
                .alter_table(
                    Table::alter()
                        .table(Alias::new("transcripts"))
                        .add_column(ColumnDef::new(Alias::new("shareToken")).string().null())
                        .to_owned(),
                )
                .await?;
        }
        runique_cli::migration::runtime::rebuild_table(
            manager,
            "transcripts",
            vec![
                ColumnDef::new(Alias::new("shareToken"))
                    .string()
                    .null()
                    .unique_key()
                    .to_owned(),
            ],
        )
        .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("transcripts"))
                    .add_column(
                        ColumnDef::new(Alias::new("shareExpiresAt"))
                            .date_time()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("transcripts"))
                    .add_column(
                        ColumnDef::new(Alias::new("shareRequireLogin"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("transcripts_guildId_kind_createdAt_idx")
                    .table(Alias::new("transcripts"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("kind"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("transcripts_sourceId_idx")
                    .table(Alias::new("transcripts"))
                    .col(Alias::new("sourceId"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "transcripts",
            "transcripts_sourceId_idx",
        )
        .await?;

        runique_cli::migration::runtime::drop_index(
            manager,
            "transcripts",
            "transcripts_guildId_kind_createdAt_idx",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "transcripts", "shareRequireLogin")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "transcripts", "shareExpiresAt")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "transcripts", "shareToken").await?;

        runique_cli::migration::runtime::drop_column(manager, "transcripts", "revision").await?;

        runique_cli::migration::runtime::drop_column(manager, "transcripts", "updatedAt").await?;

        runique_cli::migration::runtime::drop_column(manager, "transcripts", "createdById").await?;

        runique_cli::migration::runtime::drop_column(manager, "transcripts", "notes").await?;

        runique_cli::migration::runtime::drop_column(manager, "transcripts", "title").await?;

        runique_cli::migration::runtime::drop_column(manager, "transcripts", "sourceId").await?;

        runique_cli::migration::runtime::drop_column(manager, "transcripts", "kind").await?;
        Ok(())
    }
}
