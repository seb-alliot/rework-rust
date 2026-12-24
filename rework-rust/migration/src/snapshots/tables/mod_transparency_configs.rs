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
                    .table(Alias::new("mod_transparency_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("recapEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("recapChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("recapFrequency")).string().not_null().default("weekly"))
                    .col(ColumnDef::new(Alias::new("recapWeekday")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("recapMonthDay")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("recapHour")).integer().not_null().default(18))
                    .col(ColumnDef::new(Alias::new("recapNextRunAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("modlogEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("modlogChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("modlogTypes")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("modlogSources")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("modlogShowReason")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("modlogShowModerator")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("mod_transparency_configs_guildId_fkey")
                    .from(Alias::new("mod_transparency_configs"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("mod_transparency_configs_recapEnabled_recapNextRunAt_idx")
                    .table(Alias::new("mod_transparency_configs"))
                    .col(Alias::new("recapEnabled"))
                    .col(Alias::new("recapNextRunAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("mod_transparency_configs"))
                    .name("mod_transparency_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("mod_transparency_configs_recapEnabled_recapNextRunAt_idx").table(Alias::new("mod_transparency_configs")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("mod_transparency_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
