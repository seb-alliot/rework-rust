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
                    .table(Alias::new("staff_grade_changes"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("hierarchyId")).string().null())
                    .col(ColumnDef::new(Alias::new("fromGrade")).string().null())
                    .col(ColumnDef::new(Alias::new("toGrade")).string().null())
                    .col(ColumnDef::new(Alias::new("dateKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("changedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_grade_changes_guildId_fkey")
                    .from(Alias::new("staff_grade_changes"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_grade_changes_guildId_userId_idx")
                    .table(Alias::new("staff_grade_changes"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_grade_changes_userId_idx")
                    .table(Alias::new("staff_grade_changes"))
                    .col(Alias::new("userId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_grade_changes_dateKey_idx")
                    .table(Alias::new("staff_grade_changes"))
                    .col(Alias::new("dateKey"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_grade_changes"))
                    .name("staff_grade_changes_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_grade_changes_guildId_userId_idx").table(Alias::new("staff_grade_changes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("staff_grade_changes_userId_idx").table(Alias::new("staff_grade_changes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("staff_grade_changes_dateKey_idx").table(Alias::new("staff_grade_changes")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_grade_changes"))
                .to_owned())
            .await?;
        Ok(())
}
}
