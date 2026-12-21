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
                    .table(Alias::new("guild_daily_stats"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("dateKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("totalMembers")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("onlineMembers")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("idleMembers")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("dndMembers")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("offlineMembers")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("totalBots")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("totalHumans")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("messagesCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("reactionsCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("voiceMinutes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("voiceSessionsCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("membersJoined")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("membersLeft")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("sanctionsCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("warnsCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("kicksCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("timeoutsCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("bansCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("activeMembers")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("activeVoiceMembers")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("peakOnline")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("peakVoice")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("tagHolders")).integer().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .primary_key(Index::create().col(Alias::new("guildId")).col(Alias::new("dateKey")))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("guild_daily_stats_guildId_fkey")
                    .from(Alias::new("guild_daily_stats"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("guild_daily_stats"))
                    .name("guild_daily_stats_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("guild_daily_stats"))
                .to_owned())
            .await?;
        Ok(())
}
}
