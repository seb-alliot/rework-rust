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
                    .table(Alias::new("tag_automod_rules"))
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
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("effect"))
                            .string()
                            .not_null()
                            .default("BLOCK"),
                    )
                    .col(ColumnDef::new(Alias::new("targetType")).string().not_null())
                    .col(ColumnDef::new(Alias::new("targetGuildId")).string().null())
                    .col(ColumnDef::new(Alias::new("targetName")).string().null())
                    .col(ColumnDef::new(Alias::new("targetIcon")).string().null())
                    .col(ColumnDef::new(Alias::new("pattern")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("matchMode"))
                            .string()
                            .not_null()
                            .default("EXACT"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("action"))
                            .string()
                            .not_null()
                            .default("ALERT"),
                    )
                    .col(ColumnDef::new(Alias::new("durationMin")).integer().null())
                    .col(ColumnDef::new(Alias::new("roleId")).string().null())
                    .col(ColumnDef::new(Alias::new("message")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("escalateAfterMin"))
                            .integer()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("escalateAction")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("escalateDurationMin"))
                            .integer()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("expiresAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("source"))
                            .string()
                            .not_null()
                            .default("MANUAL"),
                    )
                    .col(ColumnDef::new(Alias::new("createdBy")).string().null())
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

        manager
            .create_index(
                Index::create()
                    .name("tag_automod_rules_guildId_idx")
                    .table(Alias::new("tag_automod_rules"))
                    .col(Alias::new("guildId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tag_automod_rules_targetGuildId_idx")
                    .table(Alias::new("tag_automod_rules"))
                    .col(Alias::new("targetGuildId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("tag_automod_rules"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
