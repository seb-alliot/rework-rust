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
                    .table(Alias::new("whitelabel_instances"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("slug")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("discordToken")).string().not_null())
                    .col(ColumnDef::new(Alias::new("discordClientId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("discordClientSecret")).string().not_null())
                    .col(ColumnDef::new(Alias::new("discordRedirectUri")).string().null())
                    .col(ColumnDef::new(Alias::new("dashboardUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("dashboardOrigin")).string().null())
                    .col(ColumnDef::new(Alias::new("apiPort")).integer().null())
                    .col(ColumnDef::new(Alias::new("brandName")).string().null())
                    .col(ColumnDef::new(Alias::new("brandColor")).string().not_null().default("#5865F2"))
                    .col(ColumnDef::new(Alias::new("brandLogoUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("brandFaviconUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("brandFooterText")).string().null())
                    .col(ColumnDef::new(Alias::new("jwtSecret")).string().null())
                    .col(ColumnDef::new(Alias::new("ownerId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("maxGuilds")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("whitelabel_instances_slug_idx")
                    .table(Alias::new("whitelabel_instances"))
                    .col(Alias::new("slug"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("whitelabel_instances_ownerId_idx")
                    .table(Alias::new("whitelabel_instances"))
                    .col(Alias::new("ownerId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("whitelabel_instances_enabled_idx")
                    .table(Alias::new("whitelabel_instances"))
                    .col(Alias::new("enabled"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("whitelabel_instances_slug_idx").table(Alias::new("whitelabel_instances")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("whitelabel_instances_ownerId_idx").table(Alias::new("whitelabel_instances")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("whitelabel_instances_enabled_idx").table(Alias::new("whitelabel_instances")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("whitelabel_instances"))
                .to_owned())
            .await?;
        Ok(())
}
}
