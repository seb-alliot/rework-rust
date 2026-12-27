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
                    .table(Alias::new("staff_activities"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("staffUserId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("activityDate")).date_time().not_null())
                    .col(ColumnDef::new(Alias::new("messageCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("voiceMinutes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_activities_staffUserId_fkey")
                    .from(Alias::new("staff_activities"), Alias::new("staffUserId"))
                    .to(Alias::new("staff_members"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_activities_guildId_staffUserId_activityDate_key")
                    .table(Alias::new("staff_activities"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("staffUserId"))
                    .col(Alias::new("activityDate"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_activities_guildId_activityDate_idx")
                    .table(Alias::new("staff_activities"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("activityDate"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_activities_staffUserId_activityDate_idx")
                    .table(Alias::new("staff_activities"))
                    .col(Alias::new("staffUserId"))
                    .col(Alias::new("activityDate"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_activities"))
                    .name("staff_activities_staffUserId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("staff_activities_guildId_staffUserId_activityDate_key").table(Alias::new("staff_activities")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("staff_activities_guildId_activityDate_idx").table(Alias::new("staff_activities")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("staff_activities_staffUserId_activityDate_idx").table(Alias::new("staff_activities")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_activities"))
                .to_owned())
            .await?;
        Ok(())
}
}
