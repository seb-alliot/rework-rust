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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("category")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().null())
                    .col(ColumnDef::new(Alias::new("sort_order")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("hierarchy_id")).string().null())
                    .col(ColumnDef::new(Alias::new("grade")).string().null())
                    .col(ColumnDef::new(Alias::new("grant_role_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("grant_dashboard_section")).string().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("tutoring_items_guild_id_guilds_fkey")
                    .from(Alias::new("tutoring_items"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("tutoring_items_hierarchy_id_staff_hierarchies_fkey")
                    .from(Alias::new("tutoring_items"), Alias::new("hierarchy_id"))
                    .to(Alias::new("staff_hierarchies"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tutoring_items_guild_id_sort_order")
                    .table(Alias::new("tutoring_items"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("sort_order"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tutoring_items_guild_id_hierarchy_id_grade")
                    .table(Alias::new("tutoring_items"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("hierarchy_id"))
                    .col(Alias::new("grade"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tutoring_items_hierarchy_id")
                    .table(Alias::new("tutoring_items"))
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
                    .table(Alias::new("tutoring_items"))
                    .name("tutoring_items_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("tutoring_items"))
                    .name("tutoring_items_hierarchy_id_staff_hierarchies_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tutoring_items_guild_id_sort_order").table(Alias::new("tutoring_items")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tutoring_items_guild_id_hierarchy_id_grade").table(Alias::new("tutoring_items")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tutoring_items_hierarchy_id").table(Alias::new("tutoring_items")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("tutoring_items"))
                .to_owned())
            .await?;
        Ok(())
}
}
