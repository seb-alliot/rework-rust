//! What a reading of the statistics is narrowed to: some channels, one
//! member, everyone but the staff.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;
use sea_query::ExprTrait;

use super::periods::{Range, text_asked};
use crate::{Asked, discord_id, discord_server};
use base_discord::server_content::server::{Server, kind};
use base_web::response::Failure;
use entities_team::staff_member as staff;
use guild_core::network::data_server;

/// The channels each type asked stands for.
const CHANNEL_TYPES: [(&str, [u8; 2]); 3] = [
    ("text", [kind::TEXT, kind::ANNOUNCEMENT]),
    ("voice", [kind::VOICE, kind::STAGE]),
    ("forum", [kind::FORUM, kind::MEDIA]),
];
const TENURES: [&str; 4] = ["7d", "30d", "6m", "older"];
/// The members without a tag.
const NO_TAG: &str = "none";
const LONGEST_TAG: usize = 8;

pub(crate) struct Scope {
    /// The channels kept, all without a list. A category stands for its
    /// channels, a channel for its open threads too.
    channel_ids: Option<Vec<String>>,
    /// The only member kept.
    member_id: Option<String>,
    excluded_ids: Vec<String>,
    /// Whether the members are chosen by role, tag or tenure: only the bot
    /// holds the members with those.
    pub is_by_group: bool,
    /// Whether Discord told which channels are kept, when it was asked.
    pub is_certain: bool,
    channel_asked: Option<String>,
    role_asked: Option<String>,
    without_staff: bool,
    /// The type of channel, the tag and the tenure asked.
    others_asked: String,
}

impl Scope {
    pub async fn asked(db: &ADb, guild_id: &str, asked: &Asked) -> Result<Self, Failure> {
        let id = |name: &str| text_asked(asked, name).and_then(is_discord_id);
        let channel_asked = id("channel");
        let member_id = id("userId");
        let role_asked = id("role").filter(|_| member_id.is_none());
        let without_staff = text_asked(asked, "excludeStaff") == Some("1");
        let channel_type = text_asked(asked, "channelType")
            .and_then(|asked| CHANNEL_TYPES.iter().find(|(name, _)| *name == asked));
        let tag = text_asked(asked, "tag")
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
            .filter(|tag| *tag == NO_TAG || tag.encode_utf16().count() <= LONGEST_TAG);
        let tenure = text_asked(asked, "tenure").filter(|asked| TENURES.contains(asked));

        let mut channel_ids = None;
        let mut is_certain = true;
        if channel_asked.is_some() || channel_type.is_some() {
            let (server, answered) = discord_server(guild_id).await;
            is_certain = answered;
            let server = (*server).as_ref();
            channel_ids = channel_asked
                .as_deref()
                .map(|channel_id| channels_of(server, channel_id));
            if let (Some((_, kinds)), Some(server)) = (channel_type, server) {
                let of_type = channels_of_type(server, kinds);
                channel_ids = Some(match channel_ids {
                    Some(mut kept) => {
                        kept.retain(|id| of_type.contains(id));
                        kept
                    }
                    None => of_type,
                });
            }
        }

        let excluded_ids = if without_staff {
            staff::Entity::find()
                .select_only()
                .column(staff::Column::UserId)
                .filter(staff::Column::GuildId.eq(data_server(db, guild_id).await))
                .into_tuple()
                .all(db)
                .await?
        } else {
            Vec::new()
        };
        let type_name = channel_type.map(|(name, _)| *name);
        let others_asked = if type_name.is_some() || tag.is_some() || tenure.is_some() {
            [type_name, tag, tenure]
                .map(Option::unwrap_or_default)
                .join("|")
        } else {
            String::new()
        };
        Ok(Self {
            channel_ids,
            member_id,
            excluded_ids,
            is_certain,
            is_by_group: role_asked.is_some() || tag.is_some() || tenure.is_some(),
            channel_asked,
            role_asked,
            without_staff,
            others_asked,
        })
    }

    /// Whether some channels only are kept.
    pub fn is_by_channel(&self) -> bool {
        self.channel_ids.is_some()
    }

    /// Whether some members only are kept.
    pub fn is_by_member(&self) -> bool {
        self.is_by_group || self.member_id.is_some() || !self.excluded_ids.is_empty()
    }

    /// What tells this scope apart in a cache key. The member is always
    /// there: beside another filter the bot left them out, and two members
    /// shared one answer.
    pub fn cache_key(&self, range: &Range) -> String {
        let (start, end) = range.keys();
        let channel = self.channel_asked.as_deref().unwrap_or_default();
        format!("{start}:{end}:{channel}:{}", self.members_key())
    }

    /// The same without the period and the channels.
    pub fn members_key(&self) -> String {
        let role = self.role_asked.as_deref().unwrap_or_default();
        let staff = if self.without_staff { "s" } else { "" };
        let member = match &self.member_id {
            Some(id) => format!("u{id}"),
            None => String::new(),
        };
        format!("{role}:{staff}:{member}:{}", self.others_asked)
    }

    /// The channels kept, among those `channel` names.
    pub fn of_channels(&self, channel: Expr) -> Condition {
        match &self.channel_ids {
            Some(kept) => Condition::all().add(channel.is_in(kept.iter().map(String::as_str))),
            None => Condition::all(),
        }
    }

    /// The members kept, among those `member` names.
    pub fn of_members(&self, member: Expr) -> Condition {
        let mut kept = Condition::all();
        if let Some(id) = &self.member_id {
            kept = kept.add(member.clone().eq(id.as_str()));
        }
        if !self.excluded_ids.is_empty() {
            kept = kept.add(member.is_not_in(self.excluded_ids.iter().map(String::as_str)));
        }
        kept
    }
}

fn is_discord_id(sent: &str) -> Option<String> {
    discord_id(Some(&sent.into()))
}

/// The channel asked, or those of the category asked, with their threads.
fn channels_of(server: Option<&Server>, channel_id: &str) -> Vec<String> {
    let mut ids = vec![channel_id.to_string()];
    let Some(server) = server else {
        return ids;
    };
    let is_category = server
        .channel(channel_id)
        .is_some_and(|channel| channel.kind == kind::CATEGORY);
    if is_category {
        let inside: Vec<String> = server
            .channels
            .iter()
            .filter(|channel| channel.parent_id() == Some(channel_id))
            .map(|channel| channel.id.clone())
            .collect();
        if !inside.is_empty() {
            ids = inside;
        }
    }
    with_threads(server, ids)
}

fn channels_of_type(server: &Server, kinds: &[u8; 2]) -> Vec<String> {
    let ids = server
        .channels
        .iter()
        .filter(|channel| kinds.contains(&channel.kind))
        .map(|channel| channel.id.clone())
        .collect();
    with_threads(server, ids)
}

/// The messages of a thread are counted under its own identifier: the
/// threads follow their channel.
fn with_threads(server: &Server, mut ids: Vec<String>) -> Vec<String> {
    let kept: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let threads: Vec<String> = server
        .channels
        .iter()
        .filter(|channel| channel.is_thread())
        .filter(|channel| {
            channel
                .parent_id()
                .is_some_and(|parent| kept.contains(parent))
        })
        .map(|channel| channel.id.clone())
        .collect();
    ids.extend(threads);
    ids
}
