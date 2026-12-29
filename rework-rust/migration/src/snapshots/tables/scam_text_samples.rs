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
                    .table(Alias::new("scam_text_samples"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().null())
                    .col(ColumnDef::new(Alias::new("fingerprint")).string().not_null())
                    .col(ColumnDef::new(Alias::new("sample")).string().not_null())
                    .col(ColumnDef::new(Alias::new("signals")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("domains")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("source")).string().not_null().default("HONEYPOT"))
                    .col(ColumnDef::new(Alias::new("hits")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("firstSeenAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("lastSeenAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("scam_text_samples_guildId_fkey")
                    .from(Alias::new("scam_text_samples"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("scam_text_samples_guildId_fingerprint_key")
                    .table(Alias::new("scam_text_samples"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("fingerprint"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("scam_text_samples_global_fingerprint_key")
                    .table(Alias::new("scam_text_samples"))
                    .col(Alias::new("fingerprint"))
                    .unique()
                    .and_where(Expr::col(Alias::new("guildId")).is_null())
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("scam_text_samples_fingerprint_idx")
                    .table(Alias::new("scam_text_samples"))
                    .col(Alias::new("fingerprint"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("scam_text_samples"))
                    .name("scam_text_samples_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("scam_text_samples_guildId_fingerprint_key").table(Alias::new("scam_text_samples")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("scam_text_samples_global_fingerprint_key").table(Alias::new("scam_text_samples")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("scam_text_samples_fingerprint_idx").table(Alias::new("scam_text_samples")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("scam_text_samples"))
                .to_owned())
            .await?;
        Ok(())
}
}
