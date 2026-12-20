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
                    .col(ColumnDef::new(Alias::new("link_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("staff_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("main_discord_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("staff_discord_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_server_role_mappings_link_id_staff_server_links_fkey")
                    .from(Alias::new("staff_server_role_mappings"), Alias::new("link_id"))
                    .to(Alias::new("staff_server_links"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_server_role_mappings_staff_role_id_staff_roles_fkey")
                    .from(Alias::new("staff_server_role_mappings"), Alias::new("staff_role_id"))
                    .to(Alias::new("staff_roles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_server_role_mappings_link_id_staff_role_id_uniq")
                    .table(Alias::new("staff_server_role_mappings"))
                    .col(Alias::new("link_id"))
                    .col(Alias::new("staff_role_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_server_role_mappings_link_id")
                    .table(Alias::new("staff_server_role_mappings"))
                    .col(Alias::new("link_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_server_role_mappings_staff_role_id")
                    .table(Alias::new("staff_server_role_mappings"))
                    .col(Alias::new("staff_role_id"))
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
                    .name("staff_server_role_mappings_link_id_staff_server_links_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_server_role_mappings"))
                    .name("staff_server_role_mappings_staff_role_id_staff_roles_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_server_role_mappings_link_id_staff_role_id_uniq").table(Alias::new("staff_server_role_mappings")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_server_role_mappings_link_id").table(Alias::new("staff_server_role_mappings")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_server_role_mappings_staff_role_id").table(Alias::new("staff_server_role_mappings")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_server_role_mappings"))
                .to_owned())
            .await?;
        Ok(())
}
}
