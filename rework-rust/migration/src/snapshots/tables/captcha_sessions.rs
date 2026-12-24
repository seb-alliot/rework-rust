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
                    .table(Alias::new("captcha_sessions"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("code")).string().not_null())
                    .col(ColumnDef::new(Alias::new("attempts")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("PENDING"))
                    .col(ColumnDef::new(Alias::new("mode")).string().not_null().default("IMAGE"))
                    .col(ColumnDef::new(Alias::new("messageId")).string().null())
                    .col(ColumnDef::new(Alias::new("keypad")).string().null())
                    .col(ColumnDef::new(Alias::new("input")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("awaitingTurn")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("reverify")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("heldRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("expiresAt")).date_time().not_null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("captcha_sessions_guildId_fkey")
                    .from(Alias::new("captcha_sessions"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("captcha_sessions_guildId_userId_status_idx")
                    .table(Alias::new("captcha_sessions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("captcha_sessions_status_expiresAt_idx")
                    .table(Alias::new("captcha_sessions"))
                    .col(Alias::new("status"))
                    .col(Alias::new("expiresAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("captcha_sessions"))
                    .name("captcha_sessions_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("captcha_sessions_guildId_userId_status_idx").table(Alias::new("captcha_sessions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("captcha_sessions_status_expiresAt_idx").table(Alias::new("captcha_sessions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("captcha_sessions"))
                .to_owned())
            .await?;
        Ok(())
}
}
