// runique: from m20261221_172249_create_member_jails_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("member_jails"))
                    .add_column(
                        ColumnDef::new(Alias::new("nickLocked"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("member_jails"))
                    .add_column(ColumnDef::new(Alias::new("nickBefore")).string().null())
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(manager, "member_jails", "nickBefore").await?;

        runique_cli::migration::runtime::drop_column(manager, "member_jails", "nickLocked").await?;
        Ok(())
    }
}
