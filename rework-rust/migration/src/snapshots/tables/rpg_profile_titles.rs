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
                    .table(Alias::new("rpg_profile_titles"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("profile_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("obtained_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_profile_titles_profile_id_rpg_profiles_fkey")
                    .from(Alias::new("rpg_profile_titles"), Alias::new("profile_id"))
                    .to(Alias::new("rpg_profiles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_profile_titles_title_id_rpg_titles_fkey")
                    .from(Alias::new("rpg_profile_titles"), Alias::new("title_id"))
                    .to(Alias::new("rpg_titles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_profile_titles_profile_id_title_id_uniq")
                    .table(Alias::new("rpg_profile_titles"))
                    .col(Alias::new("profile_id"))
                    .col(Alias::new("title_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_profile_titles_title_id")
                    .table(Alias::new("rpg_profile_titles"))
                    .col(Alias::new("title_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_profile_titles"))
                    .name("rpg_profile_titles_profile_id_rpg_profiles_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_profile_titles"))
                    .name("rpg_profile_titles_title_id_rpg_titles_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_profile_titles_profile_id_title_id_uniq").table(Alias::new("rpg_profile_titles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_profile_titles_title_id").table(Alias::new("rpg_profile_titles")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_profile_titles"))
                .to_owned())
            .await?;
        Ok(())
}
}
