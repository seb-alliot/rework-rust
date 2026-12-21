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
                    .table(Alias::new("workflow_temporary_roles"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("roleId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("expiresAt")).date_time().not_null())
                    .col(ColumnDef::new(Alias::new("attempts")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("workflow_temporary_roles_guildId_fkey")
                    .from(Alias::new("workflow_temporary_roles"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("workflow_temporary_roles_guildId_userId_roleId_key")
                    .table(Alias::new("workflow_temporary_roles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("roleId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("workflow_temporary_roles_expiresAt_idx")
                    .table(Alias::new("workflow_temporary_roles"))
                    .col(Alias::new("expiresAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("workflow_temporary_roles"))
                    .name("workflow_temporary_roles_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("workflow_temporary_roles_guildId_userId_roleId_key").table(Alias::new("workflow_temporary_roles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("workflow_temporary_roles_expiresAt_idx").table(Alias::new("workflow_temporary_roles")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("workflow_temporary_roles"))
                .to_owned())
            .await?;
        Ok(())
}
}
