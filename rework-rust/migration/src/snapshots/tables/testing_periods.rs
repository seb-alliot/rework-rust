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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("staff_user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("mentor_id")).string().null())
                    .col(ColumnDef::new(Alias::new("start_date")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("end_date")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new_with_type(Alias::new("status"), if manager.get_connection().get_database_backend() == sea_orm::DbBackend::Postgres { ColumnType::Enum { name: Alias::new("TestingPeriodStatus").into_iden(), variants: vec![Alias::new("ONGOING").into_iden(), Alias::new("PASSED").into_iden(), Alias::new("FAILED").into_iden()] } } else { ColumnType::String(Default::default()) }).not_null().default("ONGOING"))
                    .col(ColumnDef::new(Alias::new("planned_duration_days")).integer().not_null().default(14))
                    .col(ColumnDef::new(Alias::new("target_grade")).string().null())
                    .col(ColumnDef::new(Alias::new("hierarchy_id")).string().null())
                    .col(ColumnDef::new(Alias::new("doing_list_id")).string().null())
                    .col(ColumnDef::new(Alias::new("unlock_feature_keys")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("notes")).string().null())
                    .col(ColumnDef::new(Alias::new("last_report_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("testing_periods_staff_user_id_staff_members_fkey")
                    .from(Alias::new("testing_periods"), Alias::new("staff_user_id"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("testing_periods_mentor_id_staff_members_fkey")
                    .from(Alias::new("testing_periods"), Alias::new("mentor_id"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("testing_periods_hierarchy_id_staff_hierarchies_fkey")
                    .from(Alias::new("testing_periods"), Alias::new("hierarchy_id"))
                    .to(Alias::new("staff_hierarchies"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("testing_periods_doing_list_id_doing_lists_fkey")
                    .from(Alias::new("testing_periods"), Alias::new("doing_list_id"))
                    .to(Alias::new("doing_lists"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_testing_periods_guild_id_staff_user_id_status")
                    .table(Alias::new("testing_periods"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("staff_user_id"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_testing_periods_mentor_id_status")
                    .table(Alias::new("testing_periods"))
                    .col(Alias::new("mentor_id"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_testing_periods_guild_id_hierarchy_id")
                    .table(Alias::new("testing_periods"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("hierarchy_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_testing_periods_staff_user_id")
                    .table(Alias::new("testing_periods"))
                    .col(Alias::new("staff_user_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_testing_periods_hierarchy_id")
                    .table(Alias::new("testing_periods"))
                    .col(Alias::new("hierarchy_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_testing_periods_doing_list_id")
                    .table(Alias::new("testing_periods"))
                    .col(Alias::new("doing_list_id"))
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
                    .name("testing_periods_staff_user_id_staff_members_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("testing_periods"))
                    .name("testing_periods_mentor_id_staff_members_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("testing_periods"))
                    .name("testing_periods_hierarchy_id_staff_hierarchies_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("testing_periods"))
                    .name("testing_periods_doing_list_id_doing_lists_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_testing_periods_guild_id_staff_user_id_status").table(Alias::new("testing_periods")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_testing_periods_mentor_id_status").table(Alias::new("testing_periods")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_testing_periods_guild_id_hierarchy_id").table(Alias::new("testing_periods")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_testing_periods_staff_user_id").table(Alias::new("testing_periods")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_testing_periods_hierarchy_id").table(Alias::new("testing_periods")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_testing_periods_doing_list_id").table(Alias::new("testing_periods")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("testing_periods"))
                .to_owned())
            .await?;
        Ok(())
}
}
