// runique: from none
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
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().null())
                    .col(ColumnDef::new(Alias::new("color")).string().null())
                    .col(ColumnDef::new(Alias::new("icon")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("sort_order"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("parent_hierarchy_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("responsable_user_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("discord_role_id"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("pole_role_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("separator_role_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("separator_style"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("is_staff"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updated_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("staff_hierarchies_guild_id_guilds_fkey")
                            .from(Alias::new("staff_hierarchies"), Alias::new("guild_id"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("staff_hierarchies_parent_hierarchy_id_staff_hierarchies_fkey")
                            .from(
                                Alias::new("staff_hierarchies"),
                                Alias::new("parent_hierarchy_id"),
                            )
                            .to(Alias::new("staff_hierarchies"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_hierarchies_guild_id_name_uniq")
                    .table(Alias::new("staff_hierarchies"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("name"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_hierarchies_guild_id_sort_order")
                    .table(Alias::new("staff_hierarchies"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("sort_order"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_hierarchies_guild_id_parent_hierarchy_id")
                    .table(Alias::new("staff_hierarchies"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("parent_hierarchy_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_hierarchies_parent_hierarchy_id")
                    .table(Alias::new("staff_hierarchies"))
                    .col(Alias::new("parent_hierarchy_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("staff_hierarchies"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
