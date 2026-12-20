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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("level")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("discord_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("color")).string().null())
                    .col(ColumnDef::new(Alias::new("sort_order")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("hierarchy_id")).string().null())
                    .col(ColumnDef::new(Alias::new("is_responsable")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("clearance_level_id")).string().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_roles_clearance_level_id_staff_clearance_levels_fkey")
                    .from(Alias::new("staff_roles"), Alias::new("clearance_level_id"))
                    .to(Alias::new("staff_clearance_levels"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_roles_guild_id_guilds_fkey")
                    .from(Alias::new("staff_roles"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_roles_hierarchy_id_staff_hierarchies_fkey")
                    .from(Alias::new("staff_roles"), Alias::new("hierarchy_id"))
                    .to(Alias::new("staff_hierarchies"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_roles_guild_id_name_uniq")
                    .table(Alias::new("staff_roles"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("name"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_roles_guild_id_level")
                    .table(Alias::new("staff_roles"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("level"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_roles_guild_id_hierarchy_id")
                    .table(Alias::new("staff_roles"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("hierarchy_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_roles_clearance_level_id")
                    .table(Alias::new("staff_roles"))
                    .col(Alias::new("clearance_level_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_roles_hierarchy_id")
                    .table(Alias::new("staff_roles"))
                    .col(Alias::new("hierarchy_id"))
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
                    .name("staff_roles_clearance_level_id_staff_clearance_levels_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_roles"))
                    .name("staff_roles_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_roles"))
                    .name("staff_roles_hierarchy_id_staff_hierarchies_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_roles_guild_id_name_uniq").table(Alias::new("staff_roles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_roles_guild_id_level").table(Alias::new("staff_roles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_roles_guild_id_hierarchy_id").table(Alias::new("staff_roles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_roles_clearance_level_id").table(Alias::new("staff_roles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_roles_hierarchy_id").table(Alias::new("staff_roles")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_roles"))
                .to_owned())
            .await?;
        Ok(())
}
}
