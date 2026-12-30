//! What the messages of a member hold in a channel, in a day: their kind, their style, their
//! emojis. Only figures: nothing of what was written.
use runique::prelude::*;
use sea_query::OnConflict;

use super::{Counts, Waiting, added_to};
use base_database::db::now;
use entities_measures::message_content_daily_stat as day;

/// One count by column: a message adds one to each of those it goes in.
macro_rules! content_counts {
    ($($count:ident: $column:ident,)+) => {
        #[derive(Default, PartialEq)]
        pub struct ContentDay {
            $(pub $count: i32,)+
        }

        impl std::ops::AddAssign for ContentDay {
            fn add_assign(&mut self, more: Self) {
                $(self.$count += more.$count;)+
            }
        }

        impl Counts for ContentDay {
            /// By server, day, channel then member.
            type Key = (u64, NaiveDate, u64, u64);
            type Row = day::ActiveModel;

            fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
                &mut waiting.content_days
            }

            fn row(&self, (guild, date, channel, member): &Self::Key) -> Self::Row {
                day::ActiveModel {
                    guild_id: Set(guild.to_string()),
                    date_key: Set(date.to_string()),
                    channel_id: Set(channel.to_string()),
                    user_id: Set(member.to_string()),
                    $($count: Set(self.$count),)+
                    updated_at: Set(now()),
                    ..Default::default()
                }
            }

            fn on_conflict() -> OnConflict {
                use day::Column;

                added_to(
                    &[
                        Column::GuildId,
                        Column::DateKey,
                        Column::ChannelId,
                        Column::UserId,
                    ],
                    &[$(Column::$column,)+],
                )
                .update_column(Column::UpdatedAt)
                .to_owned()
            }
        }
    };
}

content_counts! {
    messages: Messages,
    with_emoji: WithEmoji,
    with_markdown: WithMarkdown,
    with_link: WithLink,
    with_media: WithMedia,
    reacted_messages: ReactedMessages,
    type_text: TypeText,
    type_image: TypeImage,
    type_gif: TypeGif,
    type_video: TypeVideo,
    type_sticker: TypeSticker,
    type_file: TypeFile,
    type_audio: TypeAudio,
    type_voice: TypeVoice,
    type_poll: TypePoll,
    type_link: TypeLink,
    type_forward: TypeForward,
    style_reply: StyleReply,
    style_mention: StyleMention,
    style_thread: StyleThread,
    style_edited: StyleEdited,
    emoji_only: EmojiOnly,
    len_short: LenShort,
    len_medium: LenMedium,
    len_long: LenLong,
    md_bold: MdBold,
    md_italic: MdItalic,
    md_underline: MdUnderline,
    md_strike: MdStrike,
    md_spoiler: MdSpoiler,
    md_inline_code: MdInlineCode,
    md_code_block: MdCodeBlock,
    md_quote: MdQuote,
    md_heading: MdHeading,
    md_list: MdList,
    md_masked_link: MdMaskedLink,
    md_subtext: MdSubtext,
    emoji_unicode: EmojiUnicode,
    emoji_guild: EmojiGuild,
    emoji_external: EmojiExternal,
    emoji_animated: EmojiAnimated,
    sticker_guild: StickerGuild,
    sticker_external: StickerExternal,
    sticker_standard: StickerStandard,
    gif_tenor: GifTenor,
    gif_giphy: GifGiphy,
    gif_upload: GifUpload,
    gif_other: GifOther,
    react_unicode: ReactUnicode,
    react_guild: ReactGuild,
    react_external: ReactExternal,
}
