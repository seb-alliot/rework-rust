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
                    .table(Alias::new("mcp_key_feature_accesses"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("keyId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("featureKey")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("canView"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("canModerate"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("canConfigure"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("canDelete"))
                            .boolean()
                            .not_null()
                            .default(false),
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
                    .foreign_key(
                        ForeignKey::create()
                            .name("mcp_key_feature_accesses_keyId_fkey")
                            .from(Alias::new("mcp_key_feature_accesses"), Alias::new("keyId"))
                            .to(Alias::new("mcp_api_keys"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("mcp_key_feature_accesses_keyId_featureKey_key")
                    .table(Alias::new("mcp_key_feature_accesses"))
                    .col(Alias::new("keyId"))
                    .col(Alias::new("featureKey"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("mcp_key_feature_accesses_guildId_featureKey_idx")
                    .table(Alias::new("mcp_key_feature_accesses"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("featureKey"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("mcp_key_feature_accesses"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
