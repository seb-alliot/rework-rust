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
                    .table(Alias::new("staff_manager_notes"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("staffUserId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("authorUserId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("content")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().null())
                    .col(ColumnDef::new(Alias::new("category")).string().not_null().default("NOTE"))
                    .col(ColumnDef::new(Alias::new("warningId")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_manager_notes_guildId_fkey")
                    .from(Alias::new("staff_manager_notes"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_manager_notes_staffUserId_fkey")
                    .from(Alias::new("staff_manager_notes"), Alias::new("staffUserId"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_manager_notes_authorUserId_fkey")
                    .from(Alias::new("staff_manager_notes"), Alias::new("authorUserId"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_manager_notes_staffUserId_idx")
                    .table(Alias::new("staff_manager_notes"))
                    .col(Alias::new("staffUserId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_manager_notes_guildId_idx")
                    .table(Alias::new("staff_manager_notes"))
                    .col(Alias::new("guildId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_manager_notes_authorUserId")
                    .table(Alias::new("staff_manager_notes"))
                    .col(Alias::new("authorUserId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_manager_notes"))
                    .name("staff_manager_notes_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_manager_notes"))
                    .name("staff_manager_notes_staffUserId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_manager_notes"))
                    .name("staff_manager_notes_authorUserId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_manager_notes_staffUserId_idx").table(Alias::new("staff_manager_notes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("staff_manager_notes_guildId_idx").table(Alias::new("staff_manager_notes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_manager_notes_authorUserId").table(Alias::new("staff_manager_notes")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_manager_notes"))
                .to_owned())
            .await?;
        Ok(())
}
}
