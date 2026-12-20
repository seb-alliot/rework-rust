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
                    .table(Alias::new("doing_list_items"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("list_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("column_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(ColumnDef::new(Alias::new("position")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("number")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null().default("TASK"))
                    .col(ColumnDef::new(Alias::new("estimate")).integer().null())
                    .col(ColumnDef::new(Alias::new("parent_id")).string().null())
                    .col(ColumnDef::new(Alias::new("description")).string().null())
                    .col(ColumnDef::new(Alias::new("priority")).string().null())
                    .col(ColumnDef::new(Alias::new("due_date")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("labels")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("checklist")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("source_module")).string().null())
                    .col(ColumnDef::new(Alias::new("source_id")).string().null())
                    .col(ColumnDef::new(Alias::new("staff_task_id")).string().null().unique_key())
                    .col(ColumnDef::new(Alias::new("created_by_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("doing_list_items_parent_id_doing_list_items_fkey")
                    .from(Alias::new("doing_list_items"), Alias::new("parent_id"))
                    .to(Alias::new("doing_list_items"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("doing_list_items_staff_task_id_staff_tasks_fkey")
                    .from(Alias::new("doing_list_items"), Alias::new("staff_task_id"))
                    .to(Alias::new("staff_tasks"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("doing_list_items_list_id_doing_lists_fkey")
                    .from(Alias::new("doing_list_items"), Alias::new("list_id"))
                    .to(Alias::new("doing_lists"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("doing_list_items_column_id_doing_list_columns_fkey")
                    .from(Alias::new("doing_list_items"), Alias::new("column_id"))
                    .to(Alias::new("doing_list_columns"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("doing_list_items_list_id_source_module_source_id_uniq")
                    .table(Alias::new("doing_list_items"))
                    .col(Alias::new("list_id"))
                    .col(Alias::new("source_module"))
                    .col(Alias::new("source_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("doing_list_items_list_id_number_uniq")
                    .table(Alias::new("doing_list_items"))
                    .col(Alias::new("list_id"))
                    .col(Alias::new("number"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_doing_list_items_column_id_position")
                    .table(Alias::new("doing_list_items"))
                    .col(Alias::new("column_id"))
                    .col(Alias::new("position"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_doing_list_items_parent_id")
                    .table(Alias::new("doing_list_items"))
                    .col(Alias::new("parent_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_doing_list_items_guild_id_source_module_source_id")
                    .table(Alias::new("doing_list_items"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("source_module"))
                    .col(Alias::new("source_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("doing_list_items"))
                    .name("doing_list_items_parent_id_doing_list_items_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("doing_list_items"))
                    .name("doing_list_items_staff_task_id_staff_tasks_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("doing_list_items"))
                    .name("doing_list_items_list_id_doing_lists_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("doing_list_items"))
                    .name("doing_list_items_column_id_doing_list_columns_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("doing_list_items_list_id_source_module_source_id_uniq").table(Alias::new("doing_list_items")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("doing_list_items_list_id_number_uniq").table(Alias::new("doing_list_items")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_doing_list_items_column_id_position").table(Alias::new("doing_list_items")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_doing_list_items_parent_id").table(Alias::new("doing_list_items")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_doing_list_items_guild_id_source_module_source_id").table(Alias::new("doing_list_items")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("doing_list_items"))
                .to_owned())
            .await?;
        Ok(())
}
}
