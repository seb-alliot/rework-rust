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
                    .table(Alias::new("sanction_evidence_files"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("sanctionId")).string().null())
                    .col(ColumnDef::new(Alias::new("fileName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("mimeType")).string().not_null())
                    .col(ColumnDef::new(Alias::new("size")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("data")).blob().not_null())
                    .col(
                        ColumnDef::new(Alias::new("uploadedByUserId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("sanction_evidence_files_guildId_fkey")
                            .from(Alias::new("sanction_evidence_files"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("sanction_evidence_files_sanctionId_fkey")
                            .from(
                                Alias::new("sanction_evidence_files"),
                                Alias::new("sanctionId"),
                            )
                            .to(Alias::new("sanctions"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("sanction_evidence_files_guildId_sanctionId_idx")
                    .table(Alias::new("sanction_evidence_files"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("sanctionId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("sanction_evidence_files_guildId_createdAt_idx")
                    .table(Alias::new("sanction_evidence_files"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_sanction_evidence_files_sanctionId")
                    .table(Alias::new("sanction_evidence_files"))
                    .col(Alias::new("sanctionId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("sanction_evidence_files"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
