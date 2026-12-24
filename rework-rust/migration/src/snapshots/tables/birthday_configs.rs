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
                    .table(Alias::new("birthday_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(ColumnDef::new(Alias::new("roleId")).string().null())
                    .col(ColumnDef::new(Alias::new("message")).string().null())
                    .col(ColumnDef::new(Alias::new("extraMessages")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("groupMessage")).string().null())
                    .col(ColumnDef::new(Alias::new("announceHour")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("embedEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("embedColor")).string().null())
                    .col(ColumnDef::new(Alias::new("imageUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("wishButton")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("dmEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("dmMessage")).string().null())
                    .col(ColumnDef::new(Alias::new("reminderChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("lastReminderOn")).string().null())
                    .col(ColumnDef::new(Alias::new("calendarChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("calendarMessageId")).string().null())
                    .col(ColumnDef::new(Alias::new("calendarKey")).string().null())
                    .col(ColumnDef::new(Alias::new("giftCoins")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("giftXp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("giftXpBoost")).double().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("giftRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("giftItemId")).string().null())
                    .col(ColumnDef::new(Alias::new("memberGifts")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("birthday_configs_guildId_fkey")
                    .from(Alias::new("birthday_configs"), Alias::new("guildId"))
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
                    .table(Alias::new("birthday_configs"))
                    .name("birthday_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("birthday_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
