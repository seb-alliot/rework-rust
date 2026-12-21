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
                    .table(Alias::new("member_profile_history"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("field")).string().not_null())
                    .col(ColumnDef::new(Alias::new("oldValue")).string().null())
                    .col(ColumnDef::new(Alias::new("newValue")).string().null())
                    .col(ColumnDef::new(Alias::new("recordedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("member_profile_history_guildId_fkey")
                    .from(Alias::new("member_profile_history"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_profile_history_guildId_userId_field_idx")
                    .table(Alias::new("member_profile_history"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("field"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_profile_history_guildId_userId_recordedAt_idx")
                    .table(Alias::new("member_profile_history"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("recordedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_profile_history_userId_field_idx")
                    .table(Alias::new("member_profile_history"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("field"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("member_profile_history"))
                    .name("member_profile_history_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("member_profile_history_guildId_userId_field_idx").table(Alias::new("member_profile_history")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_profile_history_guildId_userId_recordedAt_idx").table(Alias::new("member_profile_history")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_profile_history_userId_field_idx").table(Alias::new("member_profile_history")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("member_profile_history"))
                .to_owned())
            .await?;
        Ok(())
}
}
