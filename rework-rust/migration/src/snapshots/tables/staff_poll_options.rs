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
                    .table(Alias::new("staff_poll_options"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("poll_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("text")).string().not_null())
                    .col(ColumnDef::new(Alias::new("sort_order")).integer().not_null().default(0))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_poll_options_poll_id_staff_polls_fkey")
                    .from(Alias::new("staff_poll_options"), Alias::new("poll_id"))
                    .to(Alias::new("staff_polls"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_poll_options_poll_id")
                    .table(Alias::new("staff_poll_options"))
                    .col(Alias::new("poll_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_poll_options"))
                    .name("staff_poll_options_poll_id_staff_polls_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_poll_options_poll_id").table(Alias::new("staff_poll_options")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_poll_options"))
                .to_owned())
            .await?;
        Ok(())
}
}
