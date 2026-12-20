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
                    .table(Alias::new("shop_settings"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("guild_id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("approval_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("log_channel_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("grace_days"))
                            .integer()
                            .not_null()
                            .default(3),
                    )
                    .col(
                        ColumnDef::new(Alias::new("web_shop_enabled"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("web_shop_title")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("web_shop_description"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("web_shop_accent_color"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("web_shop_banner_url"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("web_shop_custom_css"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updated_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("shop_settings")).to_owned())
            .await?;
        Ok(())
    }
}
