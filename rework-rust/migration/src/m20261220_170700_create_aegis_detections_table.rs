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
                    .table(Alias::new("aegis_detections"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("message_id")).string().null())
                    .col(ColumnDef::new(Alias::new("author_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("target_user_id")).string().null())
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("source"))
                            .string()
                            .not_null()
                            .default("MESSAGE"),
                    )
                    .col(ColumnDef::new(Alias::new("toxicity")).double().null())
                    .col(ColumnDef::new(Alias::new("emotion")).string().null())
                    .col(ColumnDef::new(Alias::new("emotion_score")).double().null())
                    .col(ColumnDef::new(Alias::new("excerpt")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("action"))
                            .string()
                            .not_null()
                            .default("NONE"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("status"))
                            .string()
                            .not_null()
                            .default("PENDING"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("late"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("sanction_id")).string().null())
                    .col(ColumnDef::new(Alias::new("evidence_url")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("previous_slowmode"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("restore_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("restored_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("alert_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("alert_message_id"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("reviewed_by_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("reviewed_at"))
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
                            .name("aegis_detections_guild_id_guilds_fkey")
                            .from(Alias::new("aegis_detections"), Alias::new("guild_id"))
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
                    .name("idx_aegis_detections_guild_id_created_at")
                    .table(Alias::new("aegis_detections"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_aegis_detections_guild_id_status_created_at")
                    .table(Alias::new("aegis_detections"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("status"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_aegis_detections_guild_id_target_user_id_created_at")
                    .table(Alias::new("aegis_detections"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("target_user_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_aegis_detections_guild_id_author_id_created_at")
                    .table(Alias::new("aegis_detections"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("author_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_aegis_detections_restore_at")
                    .table(Alias::new("aegis_detections"))
                    .col(Alias::new("restore_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("aegis_detections"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
