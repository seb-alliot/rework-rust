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
                    .table(Alias::new("vision_blocks"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("author_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("list_id")).string().null())
                    .col(ColumnDef::new(Alias::new("match_id")).string().null())
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(ColumnDef::new(Alias::new("similarity")).double().null())
                    .col(ColumnDef::new(Alias::new("sanction")).string().not_null())
                    .col(ColumnDef::new(Alias::new("reason")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("vision_blocks_guild_id_guilds_fkey")
                    .from(Alias::new("vision_blocks"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_vision_blocks_guild_id_created_at")
                    .table(Alias::new("vision_blocks"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_vision_blocks_guild_id_author_id")
                    .table(Alias::new("vision_blocks"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("author_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("vision_blocks"))
                    .name("vision_blocks_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_vision_blocks_guild_id_created_at").table(Alias::new("vision_blocks")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_vision_blocks_guild_id_author_id").table(Alias::new("vision_blocks")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("vision_blocks"))
                .to_owned())
            .await?;
        Ok(())
}
}
