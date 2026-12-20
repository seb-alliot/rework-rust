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
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("date_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("messages")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("with_emoji")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("with_markdown")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("with_link")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("with_media")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("reacted_messages")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("type_text")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("type_image")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("type_gif")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("type_video")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("type_sticker")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("type_file")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("type_audio")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("type_voice")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("type_poll")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("type_link")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("type_forward")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("style_reply")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("style_mention")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("style_thread")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("style_edited")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("emoji_only")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("len_short")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("len_medium")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("len_long")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("md_bold")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("md_italic")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("md_underline")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("md_strike")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("md_spoiler")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("md_inline_code")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("md_code_block")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("md_quote")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("md_heading")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("md_list")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("md_masked_link")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("md_subtext")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("emoji_unicode")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("emoji_guild")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("emoji_external")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("emoji_animated")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("sticker_guild")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("sticker_external")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("sticker_standard")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("gif_tenor")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("gif_giphy")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("gif_upload")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("gif_other")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("react_unicode")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("react_guild")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("react_external")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("message_content_daily_stats_guild_id_guilds_fkey")
                    .from(Alias::new("message_content_daily_stats"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("message_content_daily_stats_key")
                    .table(Alias::new("message_content_daily_stats"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("date_key"))
                    .col(Alias::new("channel_id"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_message_content_daily_stats_guild_id_user_id_date_key")
                    .table(Alias::new("message_content_daily_stats"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("date_key"))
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
                    .name("message_content_daily_stats_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("message_content_daily_stats_key").table(Alias::new("message_content_daily_stats")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_message_content_daily_stats_guild_id_user_id_date_key").table(Alias::new("message_content_daily_stats")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("message_content_daily_stats"))
                .to_owned())
            .await?;
        Ok(())
}
}
