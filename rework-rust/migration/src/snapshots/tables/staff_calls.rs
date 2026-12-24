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
                    .table(Alias::new("staff_calls"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().null())
                    .col(ColumnDef::new(Alias::new("scheduledAt")).date_time().not_null())
                    .col(ColumnDef::new(Alias::new("endedAt")).date_time().null())
                    .col(ColumnDef::new_with_type(Alias::new("status"), if manager.get_connection().get_database_backend() == sea_orm::DbBackend::Postgres { ColumnType::Enum { name: Alias::new("\"CallStatus\"").into_iden(), variants: vec![Alias::new("SCHEDULED").into_iden(), Alias::new("ACTIVE").into_iden(), Alias::new("COMPLETED").into_iden(), Alias::new("CANCELED").into_iden()] } } else { ColumnType::String(Default::default()) }).not_null().default("SCHEDULED"))
                    .col(ColumnDef::new(Alias::new("creatorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelMode")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelType")).string().null())
                    .col(ColumnDef::new(Alias::new("discordChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("isTempChannel")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("startNotifiedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_calls_creatorId_fkey")
                    .from(Alias::new("staff_calls"), Alias::new("creatorId"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_calls_guildId_fkey")
                    .from(Alias::new("staff_calls"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_calls_guildId_scheduledAt_idx")
                    .table(Alias::new("staff_calls"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("scheduledAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_calls_creatorId")
                    .table(Alias::new("staff_calls"))
                    .col(Alias::new("creatorId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_calls"))
                    .name("staff_calls_creatorId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_calls"))
                    .name("staff_calls_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_calls_guildId_scheduledAt_idx").table(Alias::new("staff_calls")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_calls_creatorId").table(Alias::new("staff_calls")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_calls"))
                .to_owned())
            .await?;
        Ok(())
}
}
