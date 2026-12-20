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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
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
                        ColumnDef::new(Alias::new("action_type"))
                            .string()
                            .not_null()
                            .default("EMBED"),
                    )
                    .col(ColumnDef::new(Alias::new("role_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("role_action"))
                            .string()
                            .not_null()
                            .default("ADD"),
                    )
                    .col(ColumnDef::new(Alias::new("role_group")).string().null())
                    .col(ColumnDef::new(Alias::new("link_url")).string().null())
                    .col(ColumnDef::new(Alias::new("embed_title")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("embed_description"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("embed_color"))
                            .string()
                            .not_null()
                            .default("#5865F2"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("embed_image_url"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("embed_thumbnail_url"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("config_id")).string().not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("welcome_menu_pages_config_id_welcome_thread_configs_fkey")
                            .from(Alias::new("welcome_menu_pages"), Alias::new("config_id"))
                            .to(Alias::new("welcome_thread_configs"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_welcome_menu_pages_guild_id_order")
                    .table(Alias::new("welcome_menu_pages"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("order"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_welcome_menu_pages_config_id")
                    .table(Alias::new("welcome_menu_pages"))
                    .col(Alias::new("config_id"))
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
