//! Who wears the tag of the server, as the bot writes it down.
use runique::prelude::*;

use super::Reading;
use crate::reading::periods::{day_at_head, moved, start_of_day};
use base_discord_people::identities::tag_badge;
use entities_servers::member_profile::{Column, Entity};

/// The tag, its badge, and when each member who wears it came.
#[derive(Default)]
pub(super) struct Tag {
    tag: Option<String>,
    badge: Option<String>,
    arrivals: Vec<Option<NaiveDateTime>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownTag<'a> {
    pub clan_tag: Option<&'a str>,
    pub clan_tag_badge_url: Option<&'a str>,
    pub clan_tagged_members_count: usize,
}

impl Tag {
    pub(super) async fn read(of: Reading<'_>) -> Result<Self, DbErr> {
        type Row = (Option<String>, Option<String>, Option<NaiveDateTime>);
        let wearers: Vec<Row> = search!(Entity => GuildId eq of.data_id, GuildLeftAt isnull,
            PrimaryGuildId eq of.guild_id, PrimaryGuildTag not_null, desc PrimaryGuildUpdatedAt)
        .into_select()
        .select_only()
        .columns([
            Column::PrimaryGuildTag,
            Column::PrimaryGuildBadge,
            Column::GuildJoinedAt,
        ])
        .into_tuple()
        .all(of.db)
        .await?;
        let last = wearers.first();
        Ok(Self {
            tag: last.and_then(|(tag, ..)| tag.clone()),
            badge: last
                .and_then(|(_, badge, _)| badge.as_deref())
                .map(|badge| tag_badge(of.guild_id, badge)),
            arrivals: wearers.iter().map(|(.., joined_at)| *joined_at).collect(),
        })
    }

    pub(super) fn shown(&self) -> ShownTag<'_> {
        ShownTag {
            clan_tag: self.tag.as_deref(),
            clan_tag_badge_url: self.badge.as_deref(),
            clan_tagged_members_count: self.arrivals.len(),
        }
    }

    /// How many of those who wear it today were already there on `day`.
    pub(super) fn worn_on(&self, day: &str) -> usize {
        let Some(over) = day_at_head(day).map(|day| start_of_day(moved(day, 1))) else {
            return 0;
        };
        let arrivals = self.arrivals.iter().flatten();
        arrivals.filter(|joined_at| **joined_at < over).count()
    }
}
