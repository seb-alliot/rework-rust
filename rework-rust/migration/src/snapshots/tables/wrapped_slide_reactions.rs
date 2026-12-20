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
                    .table(Alias::new("wrapped_slide_reactions"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("slide_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("emoji")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("wrapped_slide_reactions_guild_id_guilds_fkey")
                    .from(Alias::new("wrapped_slide_reactions"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("wrapped_slide_reactions_guild_id_slide_id_emoji_user_id_uniq")
                    .table(Alias::new("wrapped_slide_reactions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("slide_id"))
                    .col(Alias::new("emoji"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_wrapped_slide_reactions_user_id")
                    .table(Alias::new("wrapped_slide_reactions"))
                    .col(Alias::new("user_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("wrapped_slide_reactions"))
                    .name("wrapped_slide_reactions_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("wrapped_slide_reactions_guild_id_slide_id_emoji_user_id_uniq").table(Alias::new("wrapped_slide_reactions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_wrapped_slide_reactions_user_id").table(Alias::new("wrapped_slide_reactions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("wrapped_slide_reactions"))
                .to_owned())
            .await?;
        Ok(())
}
}
