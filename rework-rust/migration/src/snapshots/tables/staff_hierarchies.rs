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
                    .table(Alias::new("staff_hierarchies"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().null())
                    .col(ColumnDef::new(Alias::new("color")).string().null())
                    .col(ColumnDef::new(Alias::new("icon")).string().null())
                    .col(ColumnDef::new(Alias::new("sortOrder")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("parentHierarchyId")).string().null())
                    .col(ColumnDef::new(Alias::new("responsableUserId")).string().null())
                    .col(ColumnDef::new(Alias::new("discordRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("poleRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("separatorRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("separatorStyle")).string().null())
                    .col(ColumnDef::new(Alias::new("isStaff")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_hierarchies_guildId_fkey")
                    .from(Alias::new("staff_hierarchies"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_hierarchies_parentHierarchyId_fkey")
                    .from(Alias::new("staff_hierarchies"), Alias::new("parentHierarchyId"))
                    .to(Alias::new("staff_hierarchies"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_hierarchies_guildId_name_key")
                    .table(Alias::new("staff_hierarchies"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("name"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_hierarchies_guildId_sortOrder_idx")
                    .table(Alias::new("staff_hierarchies"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("sortOrder"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_hierarchies_guildId_parentHierarchyId_idx")
                    .table(Alias::new("staff_hierarchies"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("parentHierarchyId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_hierarchies_parentHierarchyId")
                    .table(Alias::new("staff_hierarchies"))
                    .col(Alias::new("parentHierarchyId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_hierarchies"))
                    .name("staff_hierarchies_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_hierarchies"))
                    .name("staff_hierarchies_parentHierarchyId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_hierarchies_guildId_name_key").table(Alias::new("staff_hierarchies")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("staff_hierarchies_guildId_sortOrder_idx").table(Alias::new("staff_hierarchies")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("staff_hierarchies_guildId_parentHierarchyId_idx").table(Alias::new("staff_hierarchies")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_hierarchies_parentHierarchyId").table(Alias::new("staff_hierarchies")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_hierarchies"))
                .to_owned())
            .await?;
        Ok(())
}
}
