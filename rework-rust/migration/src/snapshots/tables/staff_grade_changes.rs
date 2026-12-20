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
                    .table(Alias::new("staff_grade_changes"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("hierarchy_id")).string().null())
                    .col(ColumnDef::new(Alias::new("from_grade")).string().null())
                    .col(ColumnDef::new(Alias::new("to_grade")).string().null())
                    .col(ColumnDef::new(Alias::new("date_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("changed_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_grade_changes_guild_id_guilds_fkey")
                    .from(Alias::new("staff_grade_changes"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_grade_changes_guild_id_user_id")
                    .table(Alias::new("staff_grade_changes"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_grade_changes_user_id")
                    .table(Alias::new("staff_grade_changes"))
                    .col(Alias::new("user_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_grade_changes_date_key")
                    .table(Alias::new("staff_grade_changes"))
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
                    .table(Alias::new("staff_grade_changes"))
                    .name("staff_grade_changes_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_grade_changes_guild_id_user_id").table(Alias::new("staff_grade_changes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_grade_changes_user_id").table(Alias::new("staff_grade_changes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_grade_changes_date_key").table(Alias::new("staff_grade_changes")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_grade_changes"))
                .to_owned())
            .await?;
        Ok(())
}
}
