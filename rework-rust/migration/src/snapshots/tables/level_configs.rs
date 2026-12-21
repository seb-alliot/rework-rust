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
                    .table(Alias::new("level_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("xpMin")).integer().not_null().default(15))
                    .col(ColumnDef::new(Alias::new("xpMax")).integer().not_null().default(25))
                    .col(ColumnDef::new(Alias::new("cooldownSeconds")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("vocalXpPerMin")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("levelUpChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("levelUpMessage")).string().not_null().default("Félicitations {user} ! Tu passes au niveau **{level}** ! 🎉"))
                    .col(ColumnDef::new(Alias::new("stackRewards")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("ignoredChannels")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("ignoredRoles")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("xpMultipliers")).json().null())
                    .col(ColumnDef::new(Alias::new("lengthBonusEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("lengthBonusThreshold")).integer().not_null().default(200))
                    .col(ColumnDef::new(Alias::new("lengthBonusMaxMultiplier")).double().not_null().default(2.0))
                    .col(ColumnDef::new(Alias::new("curveBaseXp")).integer().not_null().default(100))
                    .col(ColumnDef::new(Alias::new("curveLinearXp")).integer().not_null().default(200))
                    .col(ColumnDef::new(Alias::new("curveExponent")).double().not_null().default(2.0))
                    .col(ColumnDef::new(Alias::new("maxLevel")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("voiceRequireUnmuted")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("voiceRequireUndeafened")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("voiceIgnoreAfkChannel")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("voiceMinMembers")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("dailyXpCap")).integer().not_null().default(0))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("level_configs_guildId_fkey")
                    .from(Alias::new("level_configs"), Alias::new("guildId"))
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
                    .table(Alias::new("level_configs"))
                    .name("level_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("level_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
