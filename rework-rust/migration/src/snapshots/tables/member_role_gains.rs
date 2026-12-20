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
                    .table(Alias::new("member_role_gains"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("role_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("date_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("gains")).integer().not_null().default(0))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("member_role_gains_guild_id_guilds_fkey")
                    .from(Alias::new("member_role_gains"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_role_gains_guild_id_user_id_role_id_date_key_uniq")
                    .table(Alias::new("member_role_gains"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("role_id"))
                    .col(Alias::new("date_key"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_role_gains_user_id")
                    .table(Alias::new("member_role_gains"))
                    .col(Alias::new("user_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_role_gains_date_key")
                    .table(Alias::new("member_role_gains"))
                    .col(Alias::new("date_key"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("member_role_gains"))
                    .name("member_role_gains_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("member_role_gains_guild_id_user_id_role_id_date_key_uniq").table(Alias::new("member_role_gains")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_role_gains_user_id").table(Alias::new("member_role_gains")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_role_gains_date_key").table(Alias::new("member_role_gains")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("member_role_gains"))
                .to_owned())
            .await?;
        Ok(())
}
}
