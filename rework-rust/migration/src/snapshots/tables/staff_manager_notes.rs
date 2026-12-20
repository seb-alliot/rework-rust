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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("staff_user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("author_user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("content")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().null())
                    .col(ColumnDef::new(Alias::new("category")).string().not_null().default("NOTE"))
                    .col(ColumnDef::new(Alias::new("warning_id")).string().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_manager_notes_guild_id_guilds_fkey")
                    .from(Alias::new("staff_manager_notes"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_manager_notes_staff_user_id_staff_members_fkey")
                    .from(Alias::new("staff_manager_notes"), Alias::new("staff_user_id"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_manager_notes_author_user_id_staff_members_fkey")
                    .from(Alias::new("staff_manager_notes"), Alias::new("author_user_id"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_manager_notes_staff_user_id")
                    .table(Alias::new("staff_manager_notes"))
                    .col(Alias::new("staff_user_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_manager_notes_guild_id")
                    .table(Alias::new("staff_manager_notes"))
                    .col(Alias::new("guild_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_manager_notes_author_user_id")
                    .table(Alias::new("staff_manager_notes"))
                    .col(Alias::new("author_user_id"))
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
                    .name("staff_manager_notes_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_manager_notes"))
                    .name("staff_manager_notes_staff_user_id_staff_members_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_manager_notes"))
                    .name("staff_manager_notes_author_user_id_staff_members_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_manager_notes_staff_user_id").table(Alias::new("staff_manager_notes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_manager_notes_guild_id").table(Alias::new("staff_manager_notes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_manager_notes_author_user_id").table(Alias::new("staff_manager_notes")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_manager_notes"))
                .to_owned())
            .await?;
        Ok(())
}
}
