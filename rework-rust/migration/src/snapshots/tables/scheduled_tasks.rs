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
                    .table(Alias::new("scheduled_tasks"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("type")).string().not_null())
                    .col(ColumnDef::new(Alias::new("cron")).string().not_null())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("targetId")).string().null())
                    .col(ColumnDef::new(Alias::new("lastRun")).date_time().null())
                    .col(ColumnDef::new(Alias::new("message")).string().null())
                    .col(ColumnDef::new(Alias::new("messageEmbed")).json().null())
                    .col(ColumnDef::new(Alias::new("allowMentions")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("runOnce")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("giveawayTemplateId")).string().null())
                    .col(ColumnDef::new(Alias::new("xpBoostMultiplier")).double().null())
                    .col(ColumnDef::new(Alias::new("xpBoostHours")).integer().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("scheduled_tasks_giveawayTemplateId_fkey")
                    .from(Alias::new("scheduled_tasks"), Alias::new("giveawayTemplateId"))
                    .to(Alias::new("giveaway_templates"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("scheduled_tasks_guildId_fkey")
                    .from(Alias::new("scheduled_tasks"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("scheduled_tasks_guildId_idx")
                    .table(Alias::new("scheduled_tasks"))
                    .col(Alias::new("guildId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("scheduled_tasks_giveawayTemplateId_idx")
                    .table(Alias::new("scheduled_tasks"))
                    .col(Alias::new("giveawayTemplateId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("scheduled_tasks"))
                    .name("scheduled_tasks_giveawayTemplateId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("scheduled_tasks"))
                    .name("scheduled_tasks_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("scheduled_tasks_guildId_idx").table(Alias::new("scheduled_tasks")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("scheduled_tasks_giveawayTemplateId_idx").table(Alias::new("scheduled_tasks")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("scheduled_tasks"))
                .to_owned())
            .await?;
        Ok(())
}
}
