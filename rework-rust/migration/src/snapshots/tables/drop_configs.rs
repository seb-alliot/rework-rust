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
                    .table(Alias::new("drop_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("type")).string().not_null())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("items")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(ColumnDef::new(Alias::new("intervalMinutes")).integer().not_null().default(360))
                    .col(ColumnDef::new(Alias::new("activityMinMessages")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("activityWindowMinutes")).integer().not_null().default(15))
                    .col(ColumnDef::new(Alias::new("firstEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("firstMinAmount")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("firstMaxAmount")).integer().not_null().default(250))
                    .col(ColumnDef::new(Alias::new("raceEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("raceWinnerCount")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("raceMinAmount")).integer().not_null().default(25))
                    .col(ColumnDef::new(Alias::new("raceMaxAmount")).integer().not_null().default(125))
                    .col(ColumnDef::new(Alias::new("windowEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("windowDurationMinutes")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("windowMinAmount")).integer().not_null().default(15))
                    .col(ColumnDef::new(Alias::new("windowMaxAmount")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("nextDropAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("drop_configs_guildId_fkey")
                    .from(Alias::new("drop_configs"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("drop_configs_guildId_type_key")
                    .table(Alias::new("drop_configs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("type"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("drop_configs_enabled_nextDropAt_idx")
                    .table(Alias::new("drop_configs"))
                    .col(Alias::new("enabled"))
                    .col(Alias::new("nextDropAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("drop_configs"))
                    .name("drop_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("drop_configs_guildId_type_key").table(Alias::new("drop_configs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("drop_configs_enabled_nextDropAt_idx").table(Alias::new("drop_configs")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("drop_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
