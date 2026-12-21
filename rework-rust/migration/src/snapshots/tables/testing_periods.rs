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
                    .table(Alias::new("testing_periods"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("staffUserId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("mentorId")).string().null())
                    .col(ColumnDef::new(Alias::new("startDate")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("endDate")).date_time().null())
                    .col(ColumnDef::new_with_type(Alias::new("status"), if manager.get_connection().get_database_backend() == sea_orm::DbBackend::Postgres { ColumnType::Enum { name: Alias::new("\"TestingPeriodStatus\"").into_iden(), variants: vec![Alias::new("ONGOING").into_iden(), Alias::new("PASSED").into_iden(), Alias::new("FAILED").into_iden()] } } else { ColumnType::String(Default::default()) }).not_null().default("ONGOING"))
                    .col(ColumnDef::new(Alias::new("plannedDurationDays")).integer().not_null().default(14))
                    .col(ColumnDef::new(Alias::new("targetGrade")).string().null())
                    .col(ColumnDef::new(Alias::new("hierarchyId")).string().null())
                    .col(ColumnDef::new(Alias::new("doingListId")).string().null())
                    .col(ColumnDef::new(Alias::new("unlockFeatureKeys")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("notes")).string().null())
                    .col(ColumnDef::new(Alias::new("lastReportAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("testing_periods_staffUserId_fkey")
                    .from(Alias::new("testing_periods"), Alias::new("staffUserId"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("testing_periods_mentorId_fkey")
                    .from(Alias::new("testing_periods"), Alias::new("mentorId"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("testing_periods_hierarchyId_fkey")
                    .from(Alias::new("testing_periods"), Alias::new("hierarchyId"))
                    .to(Alias::new("staff_hierarchies"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("testing_periods_doingListId_fkey")
                    .from(Alias::new("testing_periods"), Alias::new("doingListId"))
                    .to(Alias::new("doing_lists"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("testing_periods_guildId_staffUserId_status_idx")
                    .table(Alias::new("testing_periods"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("staffUserId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("testing_periods_mentorId_status_idx")
                    .table(Alias::new("testing_periods"))
                    .col(Alias::new("mentorId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("testing_periods_guildId_hierarchyId_idx")
                    .table(Alias::new("testing_periods"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("hierarchyId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_testing_periods_staffUserId")
                    .table(Alias::new("testing_periods"))
                    .col(Alias::new("staffUserId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_testing_periods_hierarchyId")
                    .table(Alias::new("testing_periods"))
                    .col(Alias::new("hierarchyId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_testing_periods_doingListId")
                    .table(Alias::new("testing_periods"))
                    .col(Alias::new("doingListId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("testing_periods"))
                    .name("testing_periods_staffUserId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("testing_periods"))
                    .name("testing_periods_mentorId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("testing_periods"))
                    .name("testing_periods_hierarchyId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("testing_periods"))
                    .name("testing_periods_doingListId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("testing_periods_guildId_staffUserId_status_idx").table(Alias::new("testing_periods")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("testing_periods_mentorId_status_idx").table(Alias::new("testing_periods")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("testing_periods_guildId_hierarchyId_idx").table(Alias::new("testing_periods")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_testing_periods_staffUserId").table(Alias::new("testing_periods")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_testing_periods_hierarchyId").table(Alias::new("testing_periods")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_testing_periods_doingListId").table(Alias::new("testing_periods")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("testing_periods"))
                .to_owned())
            .await?;
        Ok(())
}
}
