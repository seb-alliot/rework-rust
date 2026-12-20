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
                    .table(Alias::new("mentor_reports"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("period_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("author_id")).string().not_null())
                    .col(ColumnDef::new_with_type(Alias::new("kind"), if manager.get_connection().get_database_backend() == sea_orm::DbBackend::Postgres { ColumnType::Enum { name: Alias::new("MentorReportType").into_iden(), variants: vec![Alias::new("POSITIVE").into_iden(), Alias::new("NEGATIVE").into_iden(), Alias::new("NEUTRAL").into_iden()] } } else { ColumnType::String(Default::default()) }).not_null())
                    .col(ColumnDef::new(Alias::new("content")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("mentor_reports_period_id_testing_periods_fkey")
                    .from(Alias::new("mentor_reports"), Alias::new("period_id"))
                    .to(Alias::new("testing_periods"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("mentor_reports_author_id_staff_members_fkey")
                    .from(Alias::new("mentor_reports"), Alias::new("author_id"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_mentor_reports_period_id")
                    .table(Alias::new("mentor_reports"))
                    .col(Alias::new("period_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_mentor_reports_author_id")
                    .table(Alias::new("mentor_reports"))
                    .col(Alias::new("author_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("mentor_reports"))
                    .name("mentor_reports_period_id_testing_periods_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("mentor_reports"))
                    .name("mentor_reports_author_id_staff_members_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_mentor_reports_period_id").table(Alias::new("mentor_reports")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_mentor_reports_author_id").table(Alias::new("mentor_reports")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("mentor_reports"))
                .to_owned())
            .await?;
        Ok(())
}
}
