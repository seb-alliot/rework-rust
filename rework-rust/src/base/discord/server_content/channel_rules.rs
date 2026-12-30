//! What a channel allows and denies, changed.
use runique::prelude::{Deserialize, Serialize};

use super::{
    channel_changes::{ChannelSettings, edit},
    channels::path_of,
};
use crate::{
    DiscordError,
    requests::{
        api::remove as remove_at,
        changes::{Target, write_rule},
        checked_id,
    },
};

/// A rule as Discord takes and gives it with a channel.
#[derive(Clone, Deserialize, Serialize)]
pub struct NewRule {
    id: String,
    #[serde(rename = "type")]
    kind: u8,
    allow: String,
    deny: String,
}

impl NewRule {
    pub fn new(target: Target<'_>, allow: u128, deny: u128) -> Self {
        Self {
            id: target.id().to_owned(),
            kind: target.kind(),
            allow: allow.to_string(),
            deny: deny.to_string(),
        }
    }

    /// The role or the member it is about.
    pub fn target_id(&self) -> &str {
        &self.id
    }

    pub fn is_about_role(&self) -> bool {
        self.kind == Target::Role(&self.id).kind()
    }

    /// What it allows, then what it denies, as Discord writes them.
    pub fn permissions(&self) -> (&str, &str) {
        (&self.allow, &self.deny)
    }

    /// Whether Discord can take it: a rule kept elsewhere may be damaged.
    pub fn makes_sense(&self) -> bool {
        self.kind <= 1
            && [&self.allow, &self.deny]
                .iter()
                .all(|bits| bits.parse::<u128>().is_ok())
    }
}

/// What changes in a rule: the permissions it names nowhere stay as they were.
#[derive(Clone, Copy, Default)]
pub struct RuleChange {
    pub allow: u128,
    pub deny: u128,
    /// Left to the server's own rules.
    pub unset: u128,
}

impl RuleChange {
    /// What a rule that allows and denies this says once changed.
    pub fn over(self, (allowed, denied): (u128, u128)) -> (u128, u128) {
        let named = self.allow | self.deny | self.unset;
        (
            (allowed & !named) | self.allow,
            (denied & !named) | self.deny,
        )
    }
}

/// Changes what the channel says of `target`, from what it says `now` (`rule_of`).
pub async fn change(
    channel_id: &str,
    target: Target<'_>,
    now: (u128, u128),
    change: RuleChange,
    reason: &str,
) -> Result<(), DiscordError> {
    write_rule(channel_id, target, change.over(now), reason).await
}

/// Removes the rule about a role or a member; none is no failure.
pub async fn remove(channel_id: &str, target_id: &str, reason: &str) -> Result<(), DiscordError> {
    let target_id = checked_id(target_id)?;
    let path = format!("{}/permissions/{target_id}", path_of(channel_id)?);
    match remove_at(&path, reason).await {
        Ok(()) | Err(DiscordError::Refused(404)) => Ok(()),
        Err(error) => Err(error),
    }
}

/// Leaves the channel with these rules only.
pub async fn replace_all(
    channel_id: &str,
    rules: Vec<NewRule>,
    reason: &str,
) -> Result<(), DiscordError> {
    let settings = ChannelSettings {
        rules: Some(rules),
        ..ChannelSettings::default()
    };
    edit(channel_id, &settings, reason).await
}
