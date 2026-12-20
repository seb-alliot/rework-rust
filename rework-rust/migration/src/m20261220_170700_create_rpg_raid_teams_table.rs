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
                    .table(Alias::new("rpg_raid_teams"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("raid_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("team_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("team_name")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("member_count"))
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("total_health"))
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("remaining_health"))
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("defeated_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("rewarded_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("rpg_raid_teams_raid_id_rpg_raids_fkey")
                            .from(Alias::new("rpg_raid_teams"), Alias::new("raid_id"))
                            .to(Alias::new("rpg_raids"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_raid_teams_raid_id_team_key_uniq")
                    .table(Alias::new("rpg_raid_teams"))
                    .col(Alias::new("raid_id"))
                    .col(Alias::new("team_key"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("rpg_raid_teams")).to_owned())
            .await?;
        Ok(())
    }
}
