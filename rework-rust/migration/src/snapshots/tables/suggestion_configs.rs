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
                    .table(Alias::new("suggestion_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("requireComment")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("voteWhileApproved")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("allowedRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("cooldownMinutes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("minAccountAgeDays")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("minMemberDays")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("notifyAuthor")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("createThread")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("voteThreshold")).integer().null())
                    .col(ColumnDef::new(Alias::new("pinAtThreshold")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("rewardXp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("rewardCoins")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("categories")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("showVoters")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("votersForModerators")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("suggestion_configs_guildId_fkey")
                    .from(Alias::new("suggestion_configs"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("suggestion_configs"))
                    .name("suggestion_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("suggestion_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
