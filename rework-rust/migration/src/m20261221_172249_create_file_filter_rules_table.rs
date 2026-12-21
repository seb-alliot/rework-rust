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
                    .table(Alias::new("file_filter_rules"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("targetId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("targetType"))
                            .string()
                            .not_null()
                            .default("CHANNEL"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("mode"))
                            .string()
                            .not_null()
                            .default("BLACKLIST"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("groups"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("extensions"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("file_filter_rules_guildId_fkey")
                            .from(Alias::new("file_filter_rules"), Alias::new("guildId"))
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
                    .name("file_filter_rules_guildId_targetId_key")
                    .table(Alias::new("file_filter_rules"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("targetId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("file_filter_rules"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
