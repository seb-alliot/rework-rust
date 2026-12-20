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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("field")).string().not_null())
                    .col(ColumnDef::new(Alias::new("old_value")).string().null())
                    .col(ColumnDef::new(Alias::new("new_value")).string().null())
                    .col(ColumnDef::new(Alias::new("recorded_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("member_profile_history_guild_id_guilds_fkey")
                    .from(Alias::new("member_profile_history"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_profile_history_guild_id_user_id_field")
                    .table(Alias::new("member_profile_history"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("field"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_profile_history_guild_id_user_id_recorded_at")
                    .table(Alias::new("member_profile_history"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("recorded_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_profile_history_user_id_field")
                    .table(Alias::new("member_profile_history"))
                    .col(Alias::new("user_id"))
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
                    .name("member_profile_history_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_profile_history_guild_id_user_id_field").table(Alias::new("member_profile_history")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_profile_history_guild_id_user_id_recorded_at").table(Alias::new("member_profile_history")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_profile_history_user_id_field").table(Alias::new("member_profile_history")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("member_profile_history"))
                .to_owned())
            .await?;
        Ok(())
}
}
