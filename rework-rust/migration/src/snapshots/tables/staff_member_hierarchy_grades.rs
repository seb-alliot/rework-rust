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
                    .table(Alias::new("staff_member_hierarchy_grades"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("staffMemberId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("hierarchyId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("grade")).string().not_null())
                    .col(ColumnDef::new(Alias::new("joinedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_member_hierarchy_grades_staffMemberId_fkey")
                    .from(Alias::new("staff_member_hierarchy_grades"), Alias::new("staffMemberId"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_member_hierarchy_grades_hierarchyId_fkey")
                    .from(Alias::new("staff_member_hierarchy_grades"), Alias::new("hierarchyId"))
                    .to(Alias::new("staff_hierarchies"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_member_hierarchy_grades_staffMemberId_hierarchyId_key")
                    .table(Alias::new("staff_member_hierarchy_grades"))
                    .col(Alias::new("staffMemberId"))
                    .col(Alias::new("hierarchyId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_member_hierarchy_grades_hierarchyId_idx")
                    .table(Alias::new("staff_member_hierarchy_grades"))
                    .col(Alias::new("hierarchyId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_member_hierarchy_grades"))
                    .name("staff_member_hierarchy_grades_staffMemberId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_member_hierarchy_grades"))
                    .name("staff_member_hierarchy_grades_hierarchyId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_member_hierarchy_grades_staffMemberId_hierarchyId_key").table(Alias::new("staff_member_hierarchy_grades")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("staff_member_hierarchy_grades_hierarchyId_idx").table(Alias::new("staff_member_hierarchy_grades")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_member_hierarchy_grades"))
                .to_owned())
            .await?;
        Ok(())
}
}
