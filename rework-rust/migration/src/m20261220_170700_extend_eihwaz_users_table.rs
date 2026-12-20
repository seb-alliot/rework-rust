// runique: from none
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.get_connection().get_database_backend() != sea_orm::DbBackend::Sqlite {
            manager
                .alter_table(
                    Table::alter()
                        .table(Alias::new("eihwaz_users"))
                        .add_column(
                            ColumnDef::new(Alias::new("id_discord"))
                                .string()
                                .null()
                                .unique_key(),
                        )
                        .to_owned(),
                )
                .await?;
        } else {
            manager
                .alter_table(
                    Table::alter()
                        .table(Alias::new("eihwaz_users"))
                        .add_column(ColumnDef::new(Alias::new("id_discord")).string().null())
                        .to_owned(),
                )
                .await?;
        }
        runique_cli::migration::runtime::rebuild_table(
            manager,
            "eihwaz_users",
            vec![
                ColumnDef::new(Alias::new("id_discord"))
                    .string()
                    .null()
                    .unique_key()
                    .to_owned(),
            ],
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(manager, "eihwaz_users", "id_discord").await?;
        Ok(())
    }
}
