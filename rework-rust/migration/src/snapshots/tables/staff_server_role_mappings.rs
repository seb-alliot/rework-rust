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
                    .table(Alias::new("staff_server_role_mappings"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("staffServerLinkId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("staffRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("mainDiscordRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("staffDiscordRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_server_role_mappings_staffServerLinkId_fkey")
                    .from(Alias::new("staff_server_role_mappings"), Alias::new("staffServerLinkId"))
                    .to(Alias::new("staff_server_links"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_server_role_mappings_staffRoleId_fkey")
                    .from(Alias::new("staff_server_role_mappings"), Alias::new("staffRoleId"))
                    .to(Alias::new("staff_roles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_server_role_mappings_staffServerLinkId_staffRoleId_key")
                    .table(Alias::new("staff_server_role_mappings"))
                    .col(Alias::new("staffServerLinkId"))
                    .col(Alias::new("staffRoleId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_server_role_mappings_staffServerLinkId_idx")
                    .table(Alias::new("staff_server_role_mappings"))
                    .col(Alias::new("staffServerLinkId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_server_role_mappings_staffRoleId")
                    .table(Alias::new("staff_server_role_mappings"))
                    .col(Alias::new("staffRoleId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_server_role_mappings"))
                    .name("staff_server_role_mappings_staffServerLinkId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_server_role_mappings"))
                    .name("staff_server_role_mappings_staffRoleId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_server_role_mappings_staffServerLinkId_staffRoleId_key").table(Alias::new("staff_server_role_mappings")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("staff_server_role_mappings_staffServerLinkId_idx").table(Alias::new("staff_server_role_mappings")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_server_role_mappings_staffRoleId").table(Alias::new("staff_server_role_mappings")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_server_role_mappings"))
                .to_owned())
            .await?;
        Ok(())
}
}
