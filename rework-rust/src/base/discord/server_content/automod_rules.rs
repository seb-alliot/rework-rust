//! The rules of Discord's own AutoMod.
use reqwest::Method;
use runique::prelude::{Deserialize, Serialize};

use crate::{
    DiscordError,
    requests::{
        api::{as_bot, change, remove_or_why},
        checked_id,
    },
};

/// What sets a rule off, under Discord's numbers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Keyword = 1,
    Spam = 3,
    KeywordPreset = 4,
    MentionSpam = 5,
    MemberProfile = 6,
}

/// What a rule looks for; each trigger reads its own part.
#[derive(Clone, Default, Serialize)]
pub struct Watched {
    #[serde(rename = "keyword_filter", skip_serializing_if = "Option::is_none")]
    pub words: Option<Vec<String>>,
    #[serde(rename = "regex_patterns", skip_serializing_if = "Option::is_none")]
    pub patterns: Option<Vec<String>>,
    /// Discord's own lists: 1 for profanity, 2 for sexual words, 3 for slurs.
    #[serde(rename = "presets", skip_serializing_if = "Option::is_none")]
    pub lists: Option<Vec<u8>>,
    #[serde(rename = "allow_list", skip_serializing_if = "Option::is_none")]
    pub allowed: Option<Vec<String>>,
    #[serde(
        rename = "mention_total_limit",
        skip_serializing_if = "Option::is_none"
    )]
    pub most_mentions: Option<u8>,
    #[serde(
        rename = "mention_raid_protection_enabled",
        skip_serializing_if = "Option::is_none"
    )]
    pub stops_mention_raids: Option<bool>,
}

/// What a rule does.
#[derive(Clone)]
pub enum Action {
    /// Holds the message back, and tells its author this.
    Block { told: Option<String> },
    /// Tells it in a channel.
    Alert { channel_id: String },
    /// Silences the author.
    TimeOut { seconds: u32 },
    /// Keeps the member from writing and speaking until their profile changes.
    BlockMember,
}

#[derive(Serialize)]
struct WrittenAction<'a> {
    #[serde(rename = "type")]
    kind: u8,
    metadata: ActionDetails<'a>,
}

#[derive(Default, Serialize)]
struct ActionDetails<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    custom_message: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    channel_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration_seconds: Option<u32>,
}

impl Action {
    fn written(&self) -> WrittenAction<'_> {
        let nothing = ActionDetails::default();
        let (kind, metadata) = match self {
            Self::Block { told } => (
                1,
                ActionDetails {
                    custom_message: told.as_deref(),
                    ..nothing
                },
            ),
            Self::Alert { channel_id } => (
                2,
                ActionDetails {
                    channel_id: Some(channel_id),
                    ..nothing
                },
            ),
            Self::TimeOut { seconds } => (
                3,
                ActionDetails {
                    duration_seconds: Some(*seconds),
                    ..nothing
                },
            ),
            Self::BlockMember => (4, nothing),
        };
        WrittenAction { kind, metadata }
    }
}

/// A rule to write whole.
#[derive(Clone)]
pub struct NewRule {
    pub name: String,
    pub trigger: Trigger,
    pub watched: Watched,
    pub actions: Vec<Action>,
    pub enabled: bool,
    /// Twenty at the most.
    pub exempt_roles: Vec<String>,
    /// Fifty at the most.
    pub exempt_channels: Vec<String>,
}

#[derive(Serialize)]
struct Written<'a> {
    name: &'a str,
    event_type: u8,
    /// Discord lets no rule change its trigger.
    #[serde(skip_serializing_if = "Option::is_none")]
    trigger_type: Option<u8>,
    trigger_metadata: &'a Watched,
    actions: Vec<WrittenAction<'a>>,
    enabled: bool,
    exempt_roles: &'a [String],
    exempt_channels: &'a [String],
}

impl NewRule {
    fn written(&self, is_new: bool) -> Written<'_> {
        const MESSAGE_SENT: u8 = 1;
        const MEMBER_CHANGED: u8 = 2;

        Written {
            name: &self.name,
            event_type: match self.trigger {
                Trigger::MemberProfile => MEMBER_CHANGED,
                _ => MESSAGE_SENT,
            },
            trigger_type: is_new.then_some(self.trigger as u8),
            trigger_metadata: &self.watched,
            actions: self.actions.iter().map(Action::written).collect(),
            enabled: self.enabled,
            exempt_roles: &self.exempt_roles,
            exempt_channels: &self.exempt_channels,
        }
    }
}

/// A rule as Discord has it.
#[derive(Deserialize)]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// Who wrote it.
    pub creator_id: String,
    trigger_type: u8,
}

impl Rule {
    pub fn is_set_off_by(&self, trigger: Trigger) -> bool {
        self.trigger_type == trigger as u8
    }
}

pub async fn all(guild_id: &str) -> Result<Vec<Rule>, DiscordError> {
    as_bot(&rules_of(guild_id)?).await
}

pub async fn create(guild_id: &str, rule: &NewRule, reason: &str) -> Result<(), DiscordError> {
    let path = rules_of(guild_id)?;
    change(Method::POST, &path, &rule.written(true), reason).await?;
    Ok(())
}

pub async fn edit(
    guild_id: &str,
    rule_id: &str,
    rule: &NewRule,
    reason: &str,
) -> Result<(), DiscordError> {
    let path = path_of(guild_id, rule_id)?;
    change(Method::PATCH, &path, &rule.written(false), reason).await?;
    Ok(())
}

/// Removes a rule, or puts it to sleep when Discord keeps it: a community server
/// can't be without the one on mentions.
pub async fn remove(guild_id: &str, rule_id: &str, reason: &str) -> Result<(), DiscordError> {
    const NEEDED_BY_COMMUNITY: u32 = 200_006;

    #[derive(Serialize)]
    struct Asleep {
        enabled: bool,
    }

    let path = path_of(guild_id, rule_id)?;
    match remove_or_why(&path, reason).await {
        Err(refusal) if refusal.code == Some(NEEDED_BY_COMMUNITY) => {
            let asleep = Asleep { enabled: false };
            change(Method::PATCH, &path, &asleep, reason).await?;
            Ok(())
        }
        removed => Ok(removed?),
    }
}

fn rules_of(guild_id: &str) -> Result<String, DiscordError> {
    let guild_id = checked_id(guild_id)?;
    Ok(format!("/guilds/{guild_id}/auto-moderation/rules"))
}

fn path_of(guild_id: &str, rule_id: &str) -> Result<String, DiscordError> {
    Ok(format!("{}/{}", rules_of(guild_id)?, checked_id(rule_id)?))
}
