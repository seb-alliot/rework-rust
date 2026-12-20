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
                    .table(Alias::new("dc_detection_samples"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("alt_user_id")).string().null())
                    .col(ColumnDef::new(Alias::new("score")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("features")).json().not_null())
                    .col(ColumnDef::new(Alias::new("label")).string().null())
                    .col(ColumnDef::new(Alias::new("decided_by_user_id")).string().null())
                    .col(ColumnDef::new(Alias::new("decided_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("dc_detection_samples_guild_id_guilds_fkey")
                    .from(Alias::new("dc_detection_samples"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_dc_detection_samples_guild_id_user_id")
                    .table(Alias::new("dc_detection_samples"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_dc_detection_samples_guild_id_label")
                    .table(Alias::new("dc_detection_samples"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("label"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_dc_detection_samples_guild_id_created_at")
                    .table(Alias::new("dc_detection_samples"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("dc_detection_samples"))
                    .name("dc_detection_samples_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_dc_detection_samples_guild_id_user_id").table(Alias::new("dc_detection_samples")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_dc_detection_samples_guild_id_label").table(Alias::new("dc_detection_samples")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_dc_detection_samples_guild_id_created_at").table(Alias::new("dc_detection_samples")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("dc_detection_samples"))
                .to_owned())
            .await?;
        Ok(())
}
}
