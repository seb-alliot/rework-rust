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
                    .table(Alias::new("welcome_menu_pages"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("order"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("label")).string().not_null())
                    .col(ColumnDef::new(Alias::new("emoji")).string().null())
                    .col(ColumnDef::new(Alias::new("summary")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("actionType"))
                            .string()
                            .not_null()
                            .default("EMBED"),
                    )
                    .col(ColumnDef::new(Alias::new("roleId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("roleAction"))
                            .string()
                            .not_null()
                            .default("ADD"),
                    )
                    .col(ColumnDef::new(Alias::new("roleGroup")).string().null())
                    .col(ColumnDef::new(Alias::new("linkUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("embedTitle")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("embedDescription"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("embedColor"))
                            .string()
                            .not_null()
                            .default("#5865F2"),
                    )
                    .col(ColumnDef::new(Alias::new("embedImageUrl")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("embedThumbnailUrl"))
                            .string()
                            .null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("welcome_menu_pages_guildId_fkey")
                            .from(Alias::new("welcome_menu_pages"), Alias::new("guildId"))
                            .to(Alias::new("welcome_thread_configs"), Alias::new("guildId"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("welcome_menu_pages_guildId_order_idx")
                    .table(Alias::new("welcome_menu_pages"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("order"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("welcome_menu_pages"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
