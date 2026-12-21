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
                    .table(Alias::new("dashboard_user_settings"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("bentoLayout")).json().null())
                    .col(
                        ColumnDef::new(Alias::new("themeId"))
                            .string()
                            .not_null()
                            .default("dark"),
                    )
                    .col(ColumnDef::new(Alias::new("customTheme")).json().null())
                    .col(
                        ColumnDef::new(Alias::new("accentColor"))
                            .string()
                            .not_null()
                            .default("violet"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("sidebarBehavior"))
                            .string()
                            .not_null()
                            .default("auto"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("compactMode"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("timezone")).string().null())
                    .col(ColumnDef::new(Alias::new("homeTodoPrefs")).json().null())
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updatedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .primary_key(
                        Index::create()
                            .col(Alias::new("guildId"))
                            .col(Alias::new("userId")),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("dashboard_user_settings_guildId_fkey")
                            .from(Alias::new("dashboard_user_settings"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("dashboard_user_settings"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
