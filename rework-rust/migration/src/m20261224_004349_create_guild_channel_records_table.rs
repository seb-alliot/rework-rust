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
                    .table(Alias::new("guild_channel_records"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("type")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("parentId")).string().null())
                    .col(ColumnDef::new(Alias::new("parentName")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("isTempVoice"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("ownerId")).string().null())
                    .col(ColumnDef::new(Alias::new("ownerName")).string().null())
                    .col(ColumnDef::new(Alias::new("deletedAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updatedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .primary_key(
                        Index::create()
                            .col(Alias::new("guildId"))
                            .col(Alias::new("channelId")),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("guild_channel_records_guildId_fkey")
                            .from(Alias::new("guild_channel_records"), Alias::new("guildId"))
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
                    .name("guild_channel_records_guildId_ownerId_idx")
                    .table(Alias::new("guild_channel_records"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("ownerId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("guild_channel_records"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
