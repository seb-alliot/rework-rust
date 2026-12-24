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
                    .table(Alias::new("custom_form_submissions"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("formId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("originGuildId")).string().null())
                    .col(ColumnDef::new(Alias::new("userId")).string().null())
                    .col(ColumnDef::new(Alias::new("username")).string().null())
                    .col(ColumnDef::new(Alias::new("userTag")).string().null())
                    .col(ColumnDef::new(Alias::new("data")).json().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("custom_form_submissions_formId_fkey")
                    .from(Alias::new("custom_form_submissions"), Alias::new("formId"))
                    .to(Alias::new("custom_forms"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("custom_form_submissions_guildId_fkey")
                    .from(Alias::new("custom_form_submissions"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("custom_form_submissions_formId_idx")
                    .table(Alias::new("custom_form_submissions"))
                    .col(Alias::new("formId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("custom_form_submissions_formId_createdAt_idx")
                    .table(Alias::new("custom_form_submissions"))
                    .col(Alias::new("formId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("custom_form_submissions_guildId_userId_idx")
                    .table(Alias::new("custom_form_submissions"))
                    .col(Alias::new("guildId"))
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
                    .table(Alias::new("custom_form_submissions"))
                    .name("custom_form_submissions_formId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("custom_form_submissions"))
                    .name("custom_form_submissions_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("custom_form_submissions_formId_idx").table(Alias::new("custom_form_submissions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("custom_form_submissions_formId_createdAt_idx").table(Alias::new("custom_form_submissions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("custom_form_submissions_guildId_userId_idx").table(Alias::new("custom_form_submissions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("custom_form_submissions"))
                .to_owned())
            .await?;
        Ok(())
}
}
