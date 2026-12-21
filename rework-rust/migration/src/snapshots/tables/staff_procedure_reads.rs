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
                    .table(Alias::new("staff_procedure_reads"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("procedureId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("staffUserId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("readAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_procedure_reads_procedureId_fkey")
                    .from(Alias::new("staff_procedure_reads"), Alias::new("procedureId"))
                    .to(Alias::new("staff_procedures"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_procedure_reads_staffUserId_fkey")
                    .from(Alias::new("staff_procedure_reads"), Alias::new("staffUserId"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_procedure_reads_procedureId_staffUserId_key")
                    .table(Alias::new("staff_procedure_reads"))
                    .col(Alias::new("procedureId"))
                    .col(Alias::new("staffUserId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_procedure_reads_staffUserId")
                    .table(Alias::new("staff_procedure_reads"))
                    .col(Alias::new("staffUserId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_procedure_reads"))
                    .name("staff_procedure_reads_procedureId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_procedure_reads"))
                    .name("staff_procedure_reads_staffUserId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_procedure_reads_procedureId_staffUserId_key").table(Alias::new("staff_procedure_reads")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_procedure_reads_staffUserId").table(Alias::new("staff_procedure_reads")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_procedure_reads"))
                .to_owned())
            .await?;
        Ok(())
}
}
