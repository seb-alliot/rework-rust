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
                    .table(Alias::new("spam_detection_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("shadowMode")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("logThreshold")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("deleteThreshold")).integer().not_null().default(55))
                    .col(ColumnDef::new(Alias::new("timeoutThreshold")).integer().not_null().default(75))
                    .col(ColumnDef::new(Alias::new("banThreshold")).integer().not_null().default(95))
                    .col(ColumnDef::new(Alias::new("timeoutMinutes")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("publicMessageEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("publicMessage")).string().null())
                    .col(ColumnDef::new(Alias::new("alertChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("bypassRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("bypassChannelIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("typingSignalEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("pasteSignalEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("crossChannelEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("duplicateEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("cadenceEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("contentEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("trustEnabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("windowSeconds")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("crossChannelThreshold")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("duplicateSimilarity")).double().not_null().default(0.85))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("spam_detection_configs_guildId_fkey")
                    .from(Alias::new("spam_detection_configs"), Alias::new("guildId"))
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
                    .table(Alias::new("spam_detection_configs"))
                    .name("spam_detection_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("spam_detection_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
