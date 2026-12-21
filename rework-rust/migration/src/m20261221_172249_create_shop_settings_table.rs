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
                        ColumnDef::new(Alias::new("guildId"))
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
                        ColumnDef::new(Alias::new("approvalChannelId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("logChannelId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("graceDays"))
                            .integer()
                            .not_null()
                            .default(3),
                    )
                    .col(
                        ColumnDef::new(Alias::new("webShopEnabled"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("webShopTitle")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("webShopDescription"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("webShopAccentColor"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("webShopBannerUrl"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("webShopCustomCss"))
                            .string()
                            .null(),
                    )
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
