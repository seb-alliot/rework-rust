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
                    .table(Alias::new("welcome_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("welcomeEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("welcomeChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("welcomeMessage")).string().not_null().default("Bienvenue {user} sur notre serveur ! 🎉"))
                    .col(ColumnDef::new(Alias::new("welcomeImageEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("welcomeImageUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("welcomeLayout")).string().not_null().default("TEXT"))
                    .col(ColumnDef::new(Alias::new("welcomeCardBackground")).string().not_null().default("KOTBO"))
                    .col(ColumnDef::new(Alias::new("welcomeCardColor")).string().null())
                    .col(ColumnDef::new(Alias::new("welcomeExtraMessages")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("welcomePingMember")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("welcomeButtons")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("welcomeDeleteOnLeave")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("leaveEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("leaveChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("leaveMessage")).string().not_null().default("Au revoir {user}... 😢"))
                    .col(ColumnDef::new(Alias::new("leaveImageEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("leaveImageUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("welcomeCardDesign")).json().null())
                    .col(ColumnDef::new(Alias::new("boostCardDesign")).json().null())
                    .col(ColumnDef::new(Alias::new("leaveCardDesign")).json().null())
                    .col(ColumnDef::new(Alias::new("boostEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("boostChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("boostMessage")).string().not_null().default("Merci pour ton boost {user} ! 🚀"))
                    .col(ColumnDef::new(Alias::new("boostImageEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("boostImageUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("joinRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("tagAutoRoleEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("tagAutoRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("statusScanEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("statusScanKeyword")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("statusScanRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("statusScanScope")).string().not_null().default("STATUS"))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("welcome_configs_guildId_fkey")
                    .from(Alias::new("welcome_configs"), Alias::new("guildId"))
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
                    .table(Alias::new("welcome_configs"))
                    .name("welcome_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("welcome_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
