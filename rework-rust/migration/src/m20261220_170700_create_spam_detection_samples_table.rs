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
                    .table(Alias::new("spam_detection_samples"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("message_id")).string().null())
                    .col(ColumnDef::new(Alias::new("score")).integer().not_null())
                    .col(
                        ColumnDef::new(Alias::new("action"))
                            .string()
                            .not_null()
                            .default("NONE"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("shadow"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("features")).json().not_null())
                    .col(
                        ColumnDef::new(Alias::new("content_preview"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("label")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("decided_by_user_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("decided_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("spam_detection_samples_guild_id_guilds_fkey")
                            .from(Alias::new("spam_detection_samples"), Alias::new("guild_id"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_spam_detection_samples_guild_id_created_at")
                    .table(Alias::new("spam_detection_samples"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_spam_detection_samples_guild_id_label")
                    .table(Alias::new("spam_detection_samples"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("label"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_spam_detection_samples_guild_id_user_id_created_at")
                    .table(Alias::new("spam_detection_samples"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("spam_detection_samples"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
