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
                    .table(Alias::new("channel_link_groups"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("name")).string().null())
                    .col(ColumnDef::new(Alias::new("ownerGuildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("relayText")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("relayImages")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("relayEmbeds")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("relayReactions")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("relayEdits")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("relayDeletes")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("relayThreads")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("relayPolls")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("relayPins")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("updateTopic")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("createdByUserId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("channel_link_groups_ownerGuildId_fkey")
                    .from(Alias::new("channel_link_groups"), Alias::new("ownerGuildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_groups_ownerGuildId_idx")
                    .table(Alias::new("channel_link_groups"))
                    .col(Alias::new("ownerGuildId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_groups_enabled_idx")
                    .table(Alias::new("channel_link_groups"))
                    .col(Alias::new("enabled"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("channel_link_groups"))
                    .name("channel_link_groups_ownerGuildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("channel_link_groups_ownerGuildId_idx").table(Alias::new("channel_link_groups")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("channel_link_groups_enabled_idx").table(Alias::new("channel_link_groups")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("channel_link_groups"))
                .to_owned())
            .await?;
        Ok(())
}
}
