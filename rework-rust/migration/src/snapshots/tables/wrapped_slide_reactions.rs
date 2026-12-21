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
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("slideId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("emoji")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .primary_key(Index::create().col(Alias::new("guildId")).col(Alias::new("slideId")).col(Alias::new("emoji")).col(Alias::new("userId")))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("wrapped_slide_reactions_guildId_fkey")
                    .from(Alias::new("wrapped_slide_reactions"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("wrapped_slide_reactions_userId_idx")
                    .table(Alias::new("wrapped_slide_reactions"))
                    .col(Alias::new("userId"))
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
                    .name("wrapped_slide_reactions_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("wrapped_slide_reactions_userId_idx").table(Alias::new("wrapped_slide_reactions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("wrapped_slide_reactions"))
                .to_owned())
            .await?;
        Ok(())
}
}
