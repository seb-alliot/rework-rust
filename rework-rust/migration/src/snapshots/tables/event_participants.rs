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
                    .table(Alias::new("event_participants"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("event_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_tag")).string().null())
                    .col(ColumnDef::new(Alias::new("username")).string().null())
                    .col(ColumnDef::new(Alias::new("score")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("last_solve_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("metadata")).json().null())
                    .col(ColumnDef::new(Alias::new("profile_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("event_participants_event_id_events_fkey")
                    .from(Alias::new("event_participants"), Alias::new("event_id"))
                    .to(Alias::new("events"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("event_participants_profile_id_member_profiles_fkey")
                    .from(Alias::new("event_participants"), Alias::new("profile_id"))
                    .to(Alias::new("member_profiles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("event_participants_event_id_user_id_uniq")
                    .table(Alias::new("event_participants"))
                    .col(Alias::new("event_id"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_event_participants_guild_id_user_id")
                    .table(Alias::new("event_participants"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_event_participants_profile_id")
                    .table(Alias::new("event_participants"))
                    .col(Alias::new("profile_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("event_participants"))
                    .name("event_participants_event_id_events_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("event_participants"))
                    .name("event_participants_profile_id_member_profiles_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("event_participants_event_id_user_id_uniq").table(Alias::new("event_participants")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_event_participants_guild_id_user_id").table(Alias::new("event_participants")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_event_participants_profile_id").table(Alias::new("event_participants")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("event_participants"))
                .to_owned())
            .await?;
        Ok(())
}
}
