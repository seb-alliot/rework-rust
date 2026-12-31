//! An invitation, as a list of them or its creation describes it.
use runique::{chrono::TimeDelta, prelude::*};
use twilight_model::gateway::payload::incoming::InviteCreate;

use base_discord::server_content::invitations::Invitation;
use base_writing::sent_values::date_in;
use discord_shared::sending::calls::tag_of;

#[derive(Clone)]
pub struct Invite {
    pub code: String,
    pub uses: i32,
    /// 0 for any number.
    pub max_uses: Option<i32>,
    pub is_temporary: bool,
    pub created_at: Option<NaiveDateTime>,
    pub expires_at: Option<NaiveDateTime>,
    /// `None` for the one of a widget, say.
    pub inviter: Option<Inviter>,
}

#[derive(Clone)]
pub struct Inviter {
    pub id: String,
    pub tag: String,
    pub username: String,
    pub is_bot: bool,
}

impl Invite {
    pub fn inviter_id(&self) -> Option<&str> {
        self.inviter.as_ref().map(|inviter| inviter.id.as_str())
    }
}

fn whole(number: impl TryInto<i32>) -> i32 {
    number.try_into().unwrap_or(i32::MAX)
}

/// 0 seconds for ever.
fn end_of(created_at: Option<NaiveDateTime>, max_age: u64) -> Option<NaiveDateTime> {
    let age = i64::try_from(max_age).ok().filter(|age| *age > 0)?;
    Some(created_at? + TimeDelta::seconds(age))
}

impl From<Invitation> for Invite {
    fn from(found: Invitation) -> Self {
        let created_at = found.created_at.as_deref().and_then(date_in);
        let expires_at = found.expires_at.as_deref().and_then(date_in);
        let max_age = u64::from(found.max_age.unwrap_or(0));
        Self {
            uses: whole(found.uses.unwrap_or(0)),
            max_uses: found.max_uses.map(whole),
            is_temporary: found.temporary,
            created_at,
            expires_at: expires_at.or_else(|| end_of(created_at, max_age)),
            inviter: found.inviter.map(|user| Inviter {
                tag: user.tag(),
                id: user.id,
                username: user.username,
                is_bot: user.bot,
            }),
            code: found.code,
        }
    }
}

impl From<&InviteCreate> for Invite {
    fn from(made: &InviteCreate) -> Self {
        let created_at = date_in(&made.created_at.iso_8601().to_string());
        Self {
            code: made.code.clone(),
            uses: i32::from(made.uses),
            max_uses: Some(whole(made.max_uses)),
            is_temporary: made.temporary,
            created_at,
            expires_at: end_of(created_at, made.max_age),
            inviter: made.inviter.as_ref().map(|user| Inviter {
                id: user.id.to_string(),
                tag: tag_of(user),
                username: user.name.clone(),
                is_bot: user.bot,
            }),
        }
    }
}
