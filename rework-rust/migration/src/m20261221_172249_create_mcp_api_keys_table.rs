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
                    .table(Alias::new("mcp_api_keys"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("keyHash"))
                            .string()
                            .not_null()
                            .unique_key(),
                    )
                    .col(ColumnDef::new(Alias::new("displayKey")).string().not_null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("permissions"),
                            ColumnType::Array(sea_query::RcOrArc::new(ColumnType::Enum {
                                name: Alias::new("\"McpKeyPermission\"").into_iden(),
                                variants: vec![
                                    Alias::new("READ_STATS").into_iden(),
                                    Alias::new("READ_MEMBERS").into_iden(),
                                    Alias::new("READ_SANCTIONS").into_iden(),
                                    Alias::new("READ_STAFF").into_iden(),
                                    Alias::new("READ_TICKETS").into_iden(),
                                    Alias::new("READ_COMMUNITY").into_iden(),
                                    Alias::new("READ_ECONOMY").into_iden(),
                                    Alias::new("READ_MODERATION").into_iden(),
                                    Alias::new("READ_ANALYTICS").into_iden(),
                                    Alias::new("WRITE_SANCTIONS").into_iden(),
                                    Alias::new("WRITE_MESSAGES").into_iden(),
                                    Alias::new("WRITE_TICKETS").into_iden(),
                                    Alias::new("WRITE_COMMUNITY").into_iden(),
                                    Alias::new("WRITE_MEMBERS").into_iden(),
                                    Alias::new("READ_WORKFLOWS").into_iden(),
                                    Alias::new("WRITE_WORKFLOWS").into_iden(),
                                    Alias::new("READ_SITE").into_iden(),
                                    Alias::new("WRITE_SITE").into_iden(),
                                ],
                            })),
                        )
                        .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("isActive"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(ColumnDef::new(Alias::new("lastUsedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("ownerId")).string().null())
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
                            .name("mcp_api_keys_guildId_fkey")
                            .from(Alias::new("mcp_api_keys"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("mcp_api_keys_guildId_isActive_idx")
                    .table(Alias::new("mcp_api_keys"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("isActive"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("mcp_api_keys")).to_owned())
            .await?;
        Ok(())
    }
}
