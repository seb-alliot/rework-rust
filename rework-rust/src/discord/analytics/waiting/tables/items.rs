//! How many times each emoji, sticker and site was used in a day. Every use is in two lines,
//! one of its channel and one of its member: the uses of the server are those of its
//! channels.
use runique::prelude::*;
use sea_query::OnConflict;

use super::{Counts, Waiting, added_to, adds_up};
use base_database::db::now;
use entities_measures::content_item_daily_stat as item;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemKind {
    EmojiUnicode,
    EmojiGuild,
    EmojiExternal,
    StickerGuild,
    StickerExternal,
    StickerStandard,
    ReactionUnicode,
    ReactionGuild,
    ReactionExternal,
    Domain,
}

impl ItemKind {
    /// As it is written in the database.
    fn name(self) -> &'static str {
        match self {
            Self::EmojiUnicode => "emoji_unicode",
            Self::EmojiGuild => "emoji_guild",
            Self::EmojiExternal => "emoji_external",
            Self::StickerGuild => "sticker_guild",
            Self::StickerExternal => "sticker_external",
            Self::StickerStandard => "sticker_standard",
            Self::ReactionUnicode => "reaction_unicode",
            Self::ReactionGuild => "reaction_guild",
            Self::ReactionExternal => "reaction_external",
            Self::Domain => "domain",
        }
    }
}

/// Which of its two lines a use is counted in.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Channel(u64),
    Member(u64),
}

#[derive(Default, PartialEq)]
pub struct ItemDay {
    pub uses: i32,
}

adds_up!(ItemDay: uses);

impl Counts for ItemDay {
    type Key = (u64, NaiveDate, ItemKind, String, Side);
    type Row = item::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.item_days
    }

    fn row(&self, (guild, date, kind, key, side): &Self::Key) -> Self::Row {
        let (channel_id, user_id) = match side {
            Side::Channel(channel) => (channel.to_string(), String::new()),
            Side::Member(member) => (String::new(), member.to_string()),
        };
        item::ActiveModel {
            guild_id: Set(guild.to_string()),
            date_key: Set(date.to_string()),
            kind: Set(kind.name().to_string()),
            key: Set(key.clone()),
            channel_id: Set(channel_id),
            user_id: Set(user_id),
            count: Set(self.uses),
            updated_at: Set(now()),
            ..Default::default()
        }
    }

    fn on_conflict() -> OnConflict {
        use item::Column;

        added_to(
            &[
                Column::GuildId,
                Column::DateKey,
                Column::Kind,
                Column::Key,
                Column::ChannelId,
                Column::UserId,
            ],
            &[Column::Count],
        )
        .update_column(Column::UpdatedAt)
        .to_owned()
    }
}
