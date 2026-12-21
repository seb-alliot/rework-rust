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
                    .table(Alias::new("message_content_daily_stats"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("dateKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("messages")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("withEmoji")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("withMarkdown")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("withLink")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("withMedia")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("reactedMessages")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("typeText")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("typeImage")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("typeGif")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("typeVideo")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("typeSticker")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("typeFile")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("typeAudio")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("typeVoice")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("typePoll")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("typeLink")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("typeForward")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("styleReply")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("styleMention")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("styleThread")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("styleEdited")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("emojiOnly")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("lenShort")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("lenMedium")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("lenLong")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("mdBold")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("mdItalic")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("mdUnderline")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("mdStrike")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("mdSpoiler")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("mdInlineCode")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("mdCodeBlock")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("mdQuote")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("mdHeading")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("mdList")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("mdMaskedLink")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("mdSubtext")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("emojiUnicode")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("emojiGuild")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("emojiExternal")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("emojiAnimated")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("stickerGuild")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("stickerExternal")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("stickerStandard")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("gifTenor")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("gifGiphy")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("gifUpload")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("gifOther")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("reactUnicode")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("reactGuild")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("reactExternal")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .primary_key(Index::create().col(Alias::new("guildId")).col(Alias::new("dateKey")).col(Alias::new("channelId")).col(Alias::new("userId")))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("message_content_daily_stats_guildId_fkey")
                    .from(Alias::new("message_content_daily_stats"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("message_content_daily_stats_guildId_userId_dateKey_idx")
                    .table(Alias::new("message_content_daily_stats"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("dateKey"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("message_content_daily_stats"))
                    .name("message_content_daily_stats_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("message_content_daily_stats_guildId_userId_dateKey_idx").table(Alias::new("message_content_daily_stats")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("message_content_daily_stats"))
                .to_owned())
            .await?;
        Ok(())
}
}
