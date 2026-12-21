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
                    .table(Alias::new("staff_roles"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("level")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("discordRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("color")).string().null())
                    .col(ColumnDef::new(Alias::new("sortOrder")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("hierarchyId")).string().null())
                    .col(ColumnDef::new(Alias::new("isResponsable")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("clearanceLevelId")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_roles_clearanceLevelId_fkey")
                    .from(Alias::new("staff_roles"), Alias::new("clearanceLevelId"))
                    .to(Alias::new("staff_clearance_levels"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_roles_guildId_fkey")
                    .from(Alias::new("staff_roles"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_roles_hierarchyId_fkey")
                    .from(Alias::new("staff_roles"), Alias::new("hierarchyId"))
                    .to(Alias::new("staff_hierarchies"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_roles_guildId_name_key")
                    .table(Alias::new("staff_roles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("name"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_roles_guildId_level_idx")
                    .table(Alias::new("staff_roles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("level"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_roles_guildId_hierarchyId_idx")
                    .table(Alias::new("staff_roles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("hierarchyId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_roles_clearanceLevelId")
                    .table(Alias::new("staff_roles"))
                    .col(Alias::new("clearanceLevelId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_roles_hierarchyId")
                    .table(Alias::new("staff_roles"))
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
                    .table(Alias::new("staff_roles"))
                    .name("staff_roles_clearanceLevelId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_roles"))
                    .name("staff_roles_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_roles"))
                    .name("staff_roles_hierarchyId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_roles_guildId_name_key").table(Alias::new("staff_roles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("staff_roles_guildId_level_idx").table(Alias::new("staff_roles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("staff_roles_guildId_hierarchyId_idx").table(Alias::new("staff_roles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_roles_clearanceLevelId").table(Alias::new("staff_roles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_roles_hierarchyId").table(Alias::new("staff_roles")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_roles"))
                .to_owned())
            .await?;
        Ok(())
}
}
