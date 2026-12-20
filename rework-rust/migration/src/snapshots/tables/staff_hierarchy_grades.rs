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
                    .table(Alias::new("staff_hierarchy_grades"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("staff_member_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("hierarchy_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("grade")).string().not_null())
                    .col(ColumnDef::new(Alias::new("joined_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_hierarchy_grades_staff_member_id_staff_members_fkey")
                    .from(Alias::new("staff_hierarchy_grades"), Alias::new("staff_member_id"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_hierarchy_grades_hierarchy_id_staff_hierarchies_fkey")
                    .from(Alias::new("staff_hierarchy_grades"), Alias::new("hierarchy_id"))
                    .to(Alias::new("staff_hierarchies"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_hierarchy_grades_staff_member_id_hierarchy_id_uniq")
                    .table(Alias::new("staff_hierarchy_grades"))
                    .col(Alias::new("staff_member_id"))
                    .col(Alias::new("hierarchy_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_hierarchy_grades_hierarchy_id")
                    .table(Alias::new("staff_hierarchy_grades"))
                    .col(Alias::new("hierarchy_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_hierarchy_grades"))
                    .name("staff_hierarchy_grades_staff_member_id_staff_members_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_hierarchy_grades"))
                    .name("staff_hierarchy_grades_hierarchy_id_staff_hierarchies_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_hierarchy_grades_staff_member_id_hierarchy_id_uniq").table(Alias::new("staff_hierarchy_grades")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_hierarchy_grades_hierarchy_id").table(Alias::new("staff_hierarchy_grades")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_hierarchy_grades"))
                .to_owned())
            .await?;
        Ok(())
}
}
