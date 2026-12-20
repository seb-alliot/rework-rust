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
                    .table(Alias::new("workflow_cooldowns"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("workflow_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("node_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("subject_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("until")).timestamp_with_time_zone().not_null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("workflow_cooldowns_workflow_id_workflows_fkey")
                    .from(Alias::new("workflow_cooldowns"), Alias::new("workflow_id"))
                    .to(Alias::new("workflows"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("workflow_cooldowns_workflow_id_node_id_subject_key_uniq")
                    .table(Alias::new("workflow_cooldowns"))
                    .col(Alias::new("workflow_id"))
                    .col(Alias::new("node_id"))
                    .col(Alias::new("subject_key"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_workflow_cooldowns_until")
                    .table(Alias::new("workflow_cooldowns"))
                    .col(Alias::new("until"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("workflow_cooldowns"))
                    .name("workflow_cooldowns_workflow_id_workflows_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("workflow_cooldowns_workflow_id_node_id_subject_key_uniq").table(Alias::new("workflow_cooldowns")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_workflow_cooldowns_until").table(Alias::new("workflow_cooldowns")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("workflow_cooldowns"))
                .to_owned())
            .await?;
        Ok(())
}
}
