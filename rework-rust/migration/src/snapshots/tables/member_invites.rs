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
                    .table(Alias::new("member_invites"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("inviteCode")).string().null())
                    .col(ColumnDef::new(Alias::new("inviterId")).string().null())
                    .col(ColumnDef::new(Alias::new("inviterTag")).string().null())
                    .col(ColumnDef::new(Alias::new("joinedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("leftAt")).date_time().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("member_invites_guildId_fkey")
                    .from(Alias::new("member_invites"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_invites_guildId_inviterId_idx")
                    .table(Alias::new("member_invites"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("inviterId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_invites_guildId_joinedAt_idx")
                    .table(Alias::new("member_invites"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("joinedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_invites_guildId_inviteCode_idx")
                    .table(Alias::new("member_invites"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("inviteCode"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_invites_guildId_userId_joinedAt_idx")
                    .table(Alias::new("member_invites"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("joinedAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("member_invites"))
                    .name("member_invites_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("member_invites_guildId_inviterId_idx").table(Alias::new("member_invites")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_invites_guildId_joinedAt_idx").table(Alias::new("member_invites")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_invites_guildId_inviteCode_idx").table(Alias::new("member_invites")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_invites_guildId_userId_joinedAt_idx").table(Alias::new("member_invites")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("member_invites"))
                .to_owned())
            .await?;
        Ok(())
}
}
