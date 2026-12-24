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
                    .table(Alias::new("guild_invites"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("code")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("inviterId")).string().null())
                    .col(ColumnDef::new(Alias::new("inviterTag")).string().null())
                    .col(ColumnDef::new(Alias::new("sourceLabel")).string().null())
                    .col(ColumnDef::new(Alias::new("uses")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("maxUses")).integer().null())
                    .col(ColumnDef::new(Alias::new("expiresAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("isTemporary")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("isDeleted")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("isSuspended")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("joinRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("allowedUserIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("guild_invites_guildId_fkey")
                    .from(Alias::new("guild_invites"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("guild_invites_guildId_inviterId_idx")
                    .table(Alias::new("guild_invites"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("inviterId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("guild_invites_guildId_createdAt_idx")
                    .table(Alias::new("guild_invites"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("guild_invites"))
                    .name("guild_invites_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("guild_invites_guildId_inviterId_idx").table(Alias::new("guild_invites")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("guild_invites_guildId_createdAt_idx").table(Alias::new("guild_invites")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("guild_invites"))
                .to_owned())
            .await?;
        Ok(())
}
}
