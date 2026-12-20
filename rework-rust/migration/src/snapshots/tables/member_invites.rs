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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("invite_code")).string().null())
                    .col(ColumnDef::new(Alias::new("inviter_id")).string().null())
                    .col(ColumnDef::new(Alias::new("inviter_tag")).string().null())
                    .col(ColumnDef::new(Alias::new("joined_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("left_at")).timestamp_with_time_zone().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("member_invites_guild_id_guilds_fkey")
                    .from(Alias::new("member_invites"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_invites_guild_id_inviter_id")
                    .table(Alias::new("member_invites"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("inviter_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_invites_guild_id_joined_at")
                    .table(Alias::new("member_invites"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("joined_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_invites_guild_id_invite_code")
                    .table(Alias::new("member_invites"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("invite_code"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_invites_guild_id_user_id_joined_at")
                    .table(Alias::new("member_invites"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("joined_at"))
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
                    .name("member_invites_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_invites_guild_id_inviter_id").table(Alias::new("member_invites")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_invites_guild_id_joined_at").table(Alias::new("member_invites")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_invites_guild_id_invite_code").table(Alias::new("member_invites")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_invites_guild_id_user_id_joined_at").table(Alias::new("member_invites")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("member_invites"))
                .to_owned())
            .await?;
        Ok(())
}
}
