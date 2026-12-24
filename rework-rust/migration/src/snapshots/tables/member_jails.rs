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
                    .table(Alias::new("member_jails"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("sanctionId")).string().null())
                    .col(ColumnDef::new(Alias::new("source")).string().not_null().default("MANUAL"))
                    .col(ColumnDef::new(Alias::new("roleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("reason")).string().null())
                    .col(ColumnDef::new(Alias::new("releaseAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("nickLocked")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("nickBefore")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .primary_key(Index::create().col(Alias::new("guildId")).col(Alias::new("userId")))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("member_jails_guildId_fkey")
                    .from(Alias::new("member_jails"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_jails_releaseAt_idx")
                    .table(Alias::new("member_jails"))
                    .col(Alias::new("releaseAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_jails_guildId_source_idx")
                    .table(Alias::new("member_jails"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("source"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("member_jails"))
                    .name("member_jails_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("member_jails_releaseAt_idx").table(Alias::new("member_jails")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_jails_guildId_source_idx").table(Alias::new("member_jails")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("member_jails"))
                .to_owned())
            .await?;
        Ok(())
}
}
