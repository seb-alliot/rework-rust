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
                    .table(Alias::new("member_jails"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("sanction_id")).string().null())
                    .col(ColumnDef::new(Alias::new("source")).string().not_null().default("MANUAL"))
                    .col(ColumnDef::new(Alias::new("role_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("reason")).string().null())
                    .col(ColumnDef::new(Alias::new("release_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("member_jails_guild_id_guilds_fkey")
                    .from(Alias::new("member_jails"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_jails_guild_id_user_id_uniq")
                    .table(Alias::new("member_jails"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_jails_release_at")
                    .table(Alias::new("member_jails"))
                    .col(Alias::new("release_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_jails_guild_id_source")
                    .table(Alias::new("member_jails"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("source"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("member_jails"))
                    .name("member_jails_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("member_jails_guild_id_user_id_uniq").table(Alias::new("member_jails")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_jails_release_at").table(Alias::new("member_jails")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_jails_guild_id_source").table(Alias::new("member_jails")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("member_jails"))
                .to_owned())
            .await?;
        Ok(())
}
}
