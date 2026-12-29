// runique: from m20261221_172249_create_staff_server_links_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("staff_server_links"))
                    .add_column(
                        ColumnDef::new(Alias::new("separateStaffPages"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(
            manager,
            "staff_server_links",
            "separateStaffPages",
        )
        .await?;
        Ok(())
    }
}
