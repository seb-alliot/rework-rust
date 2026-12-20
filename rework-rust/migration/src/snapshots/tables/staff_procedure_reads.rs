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
                    .col(ColumnDef::new(Alias::new("procedure_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("staff_user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("read_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_procedure_reads_procedure_id_staff_procedures_fkey")
                    .from(Alias::new("staff_procedure_reads"), Alias::new("procedure_id"))
                    .to(Alias::new("staff_procedures"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_procedure_reads_staff_user_id_staff_members_fkey")
                    .from(Alias::new("staff_procedure_reads"), Alias::new("staff_user_id"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_procedure_reads_procedure_id_staff_user_id_uniq")
                    .table(Alias::new("staff_procedure_reads"))
                    .col(Alias::new("procedure_id"))
                    .col(Alias::new("staff_user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_procedure_reads_staff_user_id")
                    .table(Alias::new("staff_procedure_reads"))
                    .col(Alias::new("staff_user_id"))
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
                    .name("staff_procedure_reads_procedure_id_staff_procedures_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_procedure_reads"))
                    .name("staff_procedure_reads_staff_user_id_staff_members_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_procedure_reads_procedure_id_staff_user_id_uniq").table(Alias::new("staff_procedure_reads")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_procedure_reads_staff_user_id").table(Alias::new("staff_procedure_reads")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_procedure_reads"))
                .to_owned())
            .await?;
        Ok(())
}
}
