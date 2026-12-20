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
                    .col(ColumnDef::new(Alias::new("form_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().null())
                    .col(ColumnDef::new(Alias::new("username")).string().null())
                    .col(ColumnDef::new(Alias::new("user_tag")).string().null())
                    .col(ColumnDef::new(Alias::new("data")).json().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("custom_form_submissions_form_id_custom_forms_fkey")
                    .from(Alias::new("custom_form_submissions"), Alias::new("form_id"))
                    .to(Alias::new("custom_forms"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("custom_form_submissions_guild_id_guilds_fkey")
                    .from(Alias::new("custom_form_submissions"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_custom_form_submissions_form_id")
                    .table(Alias::new("custom_form_submissions"))
                    .col(Alias::new("form_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_custom_form_submissions_form_id_created_at")
                    .table(Alias::new("custom_form_submissions"))
                    .col(Alias::new("form_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_custom_form_submissions_guild_id_user_id")
                    .table(Alias::new("custom_form_submissions"))
                    .col(Alias::new("guild_id"))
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
                    .table(Alias::new("custom_form_submissions"))
                    .name("custom_form_submissions_form_id_custom_forms_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("custom_form_submissions"))
                    .name("custom_form_submissions_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_custom_form_submissions_form_id").table(Alias::new("custom_form_submissions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_custom_form_submissions_form_id_created_at").table(Alias::new("custom_form_submissions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_custom_form_submissions_guild_id_user_id").table(Alias::new("custom_form_submissions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("custom_form_submissions"))
                .to_owned())
            .await?;
        Ok(())
}
}
