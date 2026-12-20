// runique: from none
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("rpg_skill_unlocks"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("rpg_profile_id"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("node_id")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("rank"))
                            .integer()
                            .not_null()
                            .default(1),
                    )
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updated_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("rpg_skill_unlocks_rpg_profile_id_rpg_profiles_fkey")
                            .from(
                                Alias::new("rpg_skill_unlocks"),
                                Alias::new("rpg_profile_id"),
                            )
                            .to(Alias::new("rpg_profiles"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_skill_unlocks_rpg_profile_id_node_id_uniq")
                    .table(Alias::new("rpg_skill_unlocks"))
                    .col(Alias::new("rpg_profile_id"))
                    .col(Alias::new("node_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_skill_unlocks_rpg_profile_id")
                    .table(Alias::new("rpg_skill_unlocks"))
                    .col(Alias::new("rpg_profile_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("rpg_skill_unlocks"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
