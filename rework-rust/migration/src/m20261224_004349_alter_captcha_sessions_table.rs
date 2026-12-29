// runique: from m20261221_172249_create_captcha_sessions_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("captcha_sessions"))
                    .add_column(ColumnDef::new(Alias::new("keypad")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("captcha_sessions"))
                    .add_column(
                        ColumnDef::new(Alias::new("input"))
                            .string()
                            .not_null()
                            .default(""),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("captcha_sessions"))
                    .add_column(
                        ColumnDef::new(Alias::new("reverify"))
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
                    .table(Alias::new("captcha_sessions"))
                    .add_column(
                        ColumnDef::new(Alias::new("heldRoleIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(manager, "captcha_sessions", "heldRoleIds")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "captcha_sessions", "reverify")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "captcha_sessions", "input").await?;

        runique_cli::migration::runtime::drop_column(manager, "captcha_sessions", "keypad").await?;
        Ok(())
    }
}
