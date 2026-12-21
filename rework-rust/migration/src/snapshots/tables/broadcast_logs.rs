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
                    .table(Alias::new("broadcast_logs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("sentBy")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(ColumnDef::new(Alias::new("message")).string().not_null())
                    .col(ColumnDef::new(Alias::new("color")).string().not_null().default("#5865F2"))
                    .col(ColumnDef::new(Alias::new("thumbnailUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("imageUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("footerText")).string().null())
                    .col(ColumnDef::new(Alias::new("target")).string().not_null().default("ALL"))
                    .col(ColumnDef::new(Alias::new("targetGuilds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("channelPref")).string().not_null().default("NEWS"))
                    .col(ColumnDef::new(Alias::new("pollOptions")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("pollClosesAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("feedbackLabel")).string().null())
                    .col(ColumnDef::new(Alias::new("translations")).json().null())
                    .col(ColumnDef::new(Alias::new("successCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("failCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("totalTargeted")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("SENT"))
                    .col(ColumnDef::new(Alias::new("scheduledAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("startedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("finishedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("cancelledBy")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("broadcast_logs_status_idx")
                    .table(Alias::new("broadcast_logs"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("broadcast_logs_scheduledAt_idx")
                    .table(Alias::new("broadcast_logs"))
                    .col(Alias::new("scheduledAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("broadcast_logs_createdAt_idx")
                    .table(Alias::new("broadcast_logs"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("broadcast_logs_status_idx").table(Alias::new("broadcast_logs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("broadcast_logs_scheduledAt_idx").table(Alias::new("broadcast_logs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("broadcast_logs_createdAt_idx").table(Alias::new("broadcast_logs")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("broadcast_logs"))
                .to_owned())
            .await?;
        Ok(())
}
}
