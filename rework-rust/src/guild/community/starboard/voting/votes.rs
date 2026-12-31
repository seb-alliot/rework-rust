//! Counting the votes under a message.
//!
//! Discord gives a number for each emoji, not who voted: asking for the voters would take
//! a request for every hundred of them, at each reaction. So a member who votes under the
//! message and under its copy counts twice.
use runique::prelude::Deserialize;

use crate::configuration::kept_settings::KeptSettings;
use base_discord::{
    DiscordError,
    requests::messages::{self, Posted},
};
use base_writing::sent_values::Filled;

#[derive(Clone, Copy, Default)]
pub(crate) struct Votes {
    pub up: i32,
    pub down: i32,
}

impl Votes {
    pub fn score(self) -> i32 {
        self.up - self.down
    }

    pub fn with(self, other: Self) -> Self {
        Self {
            up: self.up + other.up,
            down: self.down + other.down,
        }
    }
}

#[derive(Deserialize)]
struct Reaction {
    count: i32,
    /// Whether the bot reacted so too: it only starts the votes.
    #[serde(default)]
    me: bool,
    emoji: ReactedWith,
}

#[derive(Deserialize)]
struct ReactedWith {
    /// `None` for a plain emoji.
    id: Option<String>,
    name: Option<String>,
}

impl ReactedWith {
    /// As the settings keep it.
    fn key(&self) -> &str {
        let key = self.id.as_deref().or(self.name.as_deref());
        key.unwrap_or_default()
    }

    /// As a message writes it.
    fn written(&self) -> String {
        match &self.id {
            // An emoji its server removed has no name any more.
            Some(id) => {
                let name = self.name.filled();
                format!("<:{}:{id}>", name.unwrap_or("_"))
            }
            None => self.key().to_string(),
        }
    }
}

/// The votes under `message`, without the bot's nor the one of `left_out`.
pub(crate) async fn votes_under(
    message: &Posted,
    settings: &KeptSettings,
    left_out: Option<&str>,
) -> Result<Votes, DiscordError> {
    let mut reactions = Vec::with_capacity(message.reactions.len());
    for reaction in &message.reactions {
        reactions.extend(Reaction::deserialize(reaction).ok());
    }
    let mut votes = Votes::default();
    for reaction in reactions {
        let side = if settings.is_for(reaction.emoji.key()) {
            &mut votes.up
        } else if settings.is_against(reaction.emoji.key()) {
            &mut votes.down
        } else {
            continue;
        };
        let mut count = reaction.count - i32::from(reaction.me);
        if count > 0
            && let Some(user_id) = left_out
            && has_reacted(message, &reaction.emoji, user_id).await?
        {
            count -= 1;
        }
        *side += Ord::max(count, 0);
    }
    Ok(votes)
}

/// Discord lists the voters by identifier: asked from just before `user_id`, they come
/// first when they voted, however many there are.
async fn has_reacted(
    message: &Posted,
    emoji: &ReactedWith,
    user_id: &str,
) -> Result<bool, DiscordError> {
    let Some(before) = user_id.parse::<u64>().ok().and_then(|id| id.checked_sub(1)) else {
        return Ok(false);
    };
    let before = before.to_string();
    let (channel_id, message_id) = (&message.channel_id, &message.id);
    let voters =
        messages::who_reacted(channel_id, message_id, &emoji.written(), 1, Some(&before)).await;
    match voters {
        Ok(voters) => Ok(voters.first().is_some_and(|voter| voter.id == user_id)),
        // The reaction, or the message, went away meanwhile.
        Err(DiscordError::Refused(404)) => Ok(false),
        Err(error) => Err(error),
    }
}
