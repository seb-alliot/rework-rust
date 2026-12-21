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
                    .table(Alias::new("dc_voice_sessions"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("joinedAt"))
                            .date_time()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("leftAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("dc_voice_sessions_guildId_fkey")
                            .from(Alias::new("dc_voice_sessions"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("dc_voice_sessions_guildId_userId_joinedAt_idx")
                    .table(Alias::new("dc_voice_sessions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("joinedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("dc_voice_sessions_guildId_channelId_joinedAt_idx")
                    .table(Alias::new("dc_voice_sessions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("channelId"))
                    .col(Alias::new("joinedAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("dc_voice_sessions"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
