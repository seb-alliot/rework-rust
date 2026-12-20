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
                    .col(ColumnDef::new(Alias::new("discord_token")).string().not_null())
                    .col(ColumnDef::new(Alias::new("discord_client_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("discord_client_secret")).string().not_null())
                    .col(ColumnDef::new(Alias::new("discord_redirect_uri")).string().null())
                    .col(ColumnDef::new(Alias::new("dashboard_url")).string().null())
                    .col(ColumnDef::new(Alias::new("dashboard_origin")).string().null())
                    .col(ColumnDef::new(Alias::new("api_port")).integer().null())
                    .col(ColumnDef::new(Alias::new("brand_name")).string().null())
                    .col(ColumnDef::new(Alias::new("brand_color")).string().not_null().default("#5865F2"))
                    .col(ColumnDef::new(Alias::new("brand_logo_url")).string().null())
                    .col(ColumnDef::new(Alias::new("brand_favicon_url")).string().null())
                    .col(ColumnDef::new(Alias::new("brand_footer_text")).string().null())
                    .col(ColumnDef::new(Alias::new("jwt_secret")).string().null())
                    .col(ColumnDef::new(Alias::new("owner_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("max_guilds")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_whitelabel_instances_slug")
                    .table(Alias::new("whitelabel_instances"))
                    .col(Alias::new("slug"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_whitelabel_instances_owner_id")
                    .table(Alias::new("whitelabel_instances"))
                    .col(Alias::new("owner_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_whitelabel_instances_enabled")
                    .table(Alias::new("whitelabel_instances"))
                    .col(Alias::new("enabled"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("idx_whitelabel_instances_slug").table(Alias::new("whitelabel_instances")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_whitelabel_instances_owner_id").table(Alias::new("whitelabel_instances")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_whitelabel_instances_enabled").table(Alias::new("whitelabel_instances")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("whitelabel_instances"))
                .to_owned())
            .await?;
        Ok(())
}
}
