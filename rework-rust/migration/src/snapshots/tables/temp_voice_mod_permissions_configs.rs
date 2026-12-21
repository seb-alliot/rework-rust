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
                    .table(Alias::new("temp_voice_mod_permissions_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("canRename")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("canChangeLimit")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("canLock")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("canChangeWriteMode")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("canKickOrBan")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("canReserve")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("canTransfer")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("panelCompactMode")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("reservableRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("reservationOverflow")).string().not_null().default("ASK"))
                    .col(ColumnDef::new(Alias::new("reservationFallbackChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("panelMode")).string().not_null().default("CLASSIC"))
                    .col(ColumnDef::new(Alias::new("stateLayout")).string().not_null().default("GRID3"))
                    .col(ColumnDef::new(Alias::new("stateColors")).string().not_null().default("NEUTRAL"))
                    .col(ColumnDef::new(Alias::new("panelComponents")).string().not_null().default("V2"))
                    .col(ColumnDef::new(Alias::new("reservationFallbackMode")).string().not_null().default("ANY_ROLE"))
                    .col(ColumnDef::new(Alias::new("perGeneratorPresentation")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("handoverDmEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("handoverDelaySeconds")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("claimEmbedEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("claimWho")).string().not_null().default("present"))
                    .col(ColumnDef::new(Alias::new("moderatorClaimOverride")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("deleteWhenEmpty")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("ownerMentionPlacement")).string().not_null().default("panel"))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("temp_voice_mod_permissions_configs_guildId_fkey")
                    .from(Alias::new("temp_voice_mod_permissions_configs"), Alias::new("guildId"))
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
                    .table(Alias::new("temp_voice_mod_permissions_configs"))
                    .name("temp_voice_mod_permissions_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("temp_voice_mod_permissions_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
