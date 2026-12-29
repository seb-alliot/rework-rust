// runique: from m20261221_172249_create_confessions_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("confessions"))
                    .add_column(
                        ColumnDef::new_with_type(
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"ConfessionStatus\"").into_iden(),
                                    variants: vec![
                                        Alias::new("PENDING").into_iden(),
                                        Alias::new("PUBLISHED").into_iden(),
                                        Alias::new("REJECTED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("PUBLISHED"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("confessions"))
                    .add_column(
                        ColumnDef::new(Alias::new("repliesOpen"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("confessions"))
                    .add_column(
                        ColumnDef::new(Alias::new("sensitive"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("confessions"))
                    .add_column(
                        ColumnDef::new(Alias::new("authorNotified"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("confessions"))
                    .add_column(
                        ColumnDef::new(Alias::new("notifyReplies"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("confessions"))
                    .add_column(
                        ColumnDef::new(Alias::new("replyNotifiedAt"))
                            .date_time()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(manager, "confessions", "replyNotifiedAt")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "confessions", "notifyReplies")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "confessions", "authorNotified")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "confessions", "sensitive").await?;

        runique_cli::migration::runtime::drop_column(manager, "confessions", "repliesOpen").await?;

        runique_cli::migration::runtime::drop_column(manager, "confessions", "status").await?;
        Ok(())
    }
}
