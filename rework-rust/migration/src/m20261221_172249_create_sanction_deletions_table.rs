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
                    .table(Alias::new("sanction_deletions"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("sanctionId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("snapshot")).json().not_null())
                    .col(
                        ColumnDef::new(Alias::new("reportIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("evidenceFileIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("deletedByUserId"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("deletedByTag")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("deletedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(ColumnDef::new(Alias::new("restoredAt")).date_time().null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("sanction_deletions_guildId_fkey")
                            .from(Alias::new("sanction_deletions"), Alias::new("guildId"))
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
                    .name("sanction_deletions_guildId_deletedAt_idx")
                    .table(Alias::new("sanction_deletions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("deletedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("sanction_deletions_deletedAt_idx")
                    .table(Alias::new("sanction_deletions"))
                    .col(Alias::new("deletedAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("sanction_deletions"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
