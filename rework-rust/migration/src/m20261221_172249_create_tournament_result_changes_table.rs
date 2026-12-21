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
                    .table(Alias::new("tournament_result_changes"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("tournamentId"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("phase")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("stage")).string().not_null())
                    .col(ColumnDef::new(Alias::new("round")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("position")).integer().not_null())
                    .col(
                        ColumnDef::new(Alias::new("matchNumber"))
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("entrantIds"))
                            .array(ColumnType::Text)
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("scores"))
                            .array(ColumnType::Integer)
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("previousEntrantIds"))
                            .array(ColumnType::Text)
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("previousScores"))
                            .array(ColumnType::Integer)
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("changedBy")).string().null())
                    .col(ColumnDef::new(Alias::new("undoneAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("undoneBy")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("tournament_result_changes_tournamentId_fkey")
                            .from(
                                Alias::new("tournament_result_changes"),
                                Alias::new("tournamentId"),
                            )
                            .to(Alias::new("tournaments"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tournament_result_changes_tournamentId_createdAt_idx")
                    .table(Alias::new("tournament_result_changes"))
                    .col(Alias::new("tournamentId"))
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
                    .table(Alias::new("tournament_result_changes"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
