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
                    .col(ColumnDef::new(Alias::new("listId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("columnId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(ColumnDef::new(Alias::new("position")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("number")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("type")).string().not_null().default("TASK"))
                    .col(ColumnDef::new(Alias::new("estimate")).integer().null())
                    .col(ColumnDef::new(Alias::new("parentId")).string().null())
                    .col(ColumnDef::new(Alias::new("description")).string().null())
                    .col(ColumnDef::new(Alias::new("priority")).string().null())
                    .col(ColumnDef::new(Alias::new("dueDate")).date_time().null())
                    .col(ColumnDef::new(Alias::new("labels")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("checklist")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("sourceModule")).string().null())
                    .col(ColumnDef::new(Alias::new("sourceId")).string().null())
                    .col(ColumnDef::new(Alias::new("staffTaskId")).string().null().unique_key())
                    .col(ColumnDef::new(Alias::new("createdById")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("doing_list_items_parentId_fkey")
                    .from(Alias::new("doing_list_items"), Alias::new("parentId"))
                    .to(Alias::new("doing_list_items"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("doing_list_items_staffTaskId_fkey")
                    .from(Alias::new("doing_list_items"), Alias::new("staffTaskId"))
                    .to(Alias::new("staff_tasks"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("doing_list_items_listId_fkey")
                    .from(Alias::new("doing_list_items"), Alias::new("listId"))
                    .to(Alias::new("doing_lists"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("doing_list_items_columnId_fkey")
                    .from(Alias::new("doing_list_items"), Alias::new("columnId"))
                    .to(Alias::new("doing_list_columns"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("doing_list_items_listId_sourceModule_sourceId_key")
                    .table(Alias::new("doing_list_items"))
                    .col(Alias::new("listId"))
                    .col(Alias::new("sourceModule"))
                    .col(Alias::new("sourceId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("doing_list_items_listId_number_key")
                    .table(Alias::new("doing_list_items"))
                    .col(Alias::new("listId"))
                    .col(Alias::new("number"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("doing_list_items_columnId_position_idx")
                    .table(Alias::new("doing_list_items"))
                    .col(Alias::new("columnId"))
                    .col(Alias::new("position"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("doing_list_items_parentId_idx")
                    .table(Alias::new("doing_list_items"))
                    .col(Alias::new("parentId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("doing_list_items_guildId_sourceModule_sourceId_idx")
                    .table(Alias::new("doing_list_items"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("sourceModule"))
                    .col(Alias::new("sourceId"))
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
                    .name("doing_list_items_parentId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("doing_list_items"))
                    .name("doing_list_items_staffTaskId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("doing_list_items"))
                    .name("doing_list_items_listId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("doing_list_items"))
                    .name("doing_list_items_columnId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("doing_list_items_listId_sourceModule_sourceId_key").table(Alias::new("doing_list_items")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("doing_list_items_listId_number_key").table(Alias::new("doing_list_items")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("doing_list_items_columnId_position_idx").table(Alias::new("doing_list_items")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("doing_list_items_parentId_idx").table(Alias::new("doing_list_items")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("doing_list_items_guildId_sourceModule_sourceId_idx").table(Alias::new("doing_list_items")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("doing_list_items"))
                .to_owned())
            .await?;
        Ok(())
}
}
