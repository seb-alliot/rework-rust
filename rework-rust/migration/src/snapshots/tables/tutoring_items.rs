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
                    .table(Alias::new("tutoring_items"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("category")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().null())
                    .col(ColumnDef::new(Alias::new("sortOrder")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("hierarchyId")).string().null())
                    .col(ColumnDef::new(Alias::new("grade")).string().null())
                    .col(ColumnDef::new(Alias::new("grantRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("grantDashboardSection")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("tutoring_items_guildId_fkey")
                    .from(Alias::new("tutoring_items"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("tutoring_items_hierarchyId_fkey")
                    .from(Alias::new("tutoring_items"), Alias::new("hierarchyId"))
                    .to(Alias::new("staff_hierarchies"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tutoring_items_guildId_sortOrder_idx")
                    .table(Alias::new("tutoring_items"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("sortOrder"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tutoring_items_guildId_hierarchyId_grade_idx")
                    .table(Alias::new("tutoring_items"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("hierarchyId"))
                    .col(Alias::new("grade"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tutoring_items_hierarchyId")
                    .table(Alias::new("tutoring_items"))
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
                    .table(Alias::new("tutoring_items"))
                    .name("tutoring_items_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("tutoring_items"))
                    .name("tutoring_items_hierarchyId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("tutoring_items_guildId_sortOrder_idx").table(Alias::new("tutoring_items")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("tutoring_items_guildId_hierarchyId_grade_idx").table(Alias::new("tutoring_items")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tutoring_items_hierarchyId").table(Alias::new("tutoring_items")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("tutoring_items"))
                .to_owned())
            .await?;
        Ok(())
}
}
