//! The members of a server as the bot shows those it holds in its memory:
//! someone who left keeps their account's name at most, whatever name they
//! had on the server. The day they left is written in `member_profiles`.
use runique::{prelude::*, utils::aliases::ADb};

use super::identities::{avatar_of, most_asked, resized};
use crate::{common::database::data_server::data_server, discord::server_content::server};
use entities_servers::member_profile as profile;

/// What is known of someone, on the server or gone.
pub struct Known {
    is_here: bool,
    shown: Option<String>,
    account: Option<String>,
    picture: Option<String>,
}

impl Known {
    fn if_here<'a>(&'a self, text: &'a Option<String>) -> Option<&'a str> {
        text.as_deref().filter(|_| self.is_here)
    }

    /// The name a member shows on the server, `None` once they left.
    pub fn shown_here(&self) -> Option<&str> {
        self.if_here(&self.shown)
    }

    /// The name of a member's account, `None` once they left.
    pub fn account_here(&self) -> Option<&str> {
        self.if_here(&self.account)
    }

    /// The picture of a member, `None` once they left.
    pub fn picture_here(&self) -> Option<&str> {
        self.if_here(&self.picture)
    }

    /// The name shown on the server, their account's once they left.
    pub fn name(&self) -> Option<&str> {
        self.shown_here().or(self.account.as_deref())
    }

    /// The name they showed on the server, even once they left.
    pub fn shown_name(&self) -> Option<&str> {
        self.shown.as_deref()
    }

    /// The name of their account, even once they left.
    pub fn account_name(&self) -> Option<&str> {
        self.account.as_deref()
    }

    pub fn picture(&self) -> Option<&str> {
        self.picture.as_deref()
    }
}

/// A line of `member_profiles`: the identifier, the names on the server, of
/// the person and of the account, the picture, and the day they left.
type Written = (
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<NaiveDateTime>,
);

/// The picture Discord draws for an account without one.
pub fn usual_picture(user_id: &str) -> String {
    let index = user_id.parse::<u64>().map_or(0, |id| (id >> 22) % 6);
    format!("https://cdn.discordapp.com/embed/avatars/{index}.png")
}

/// The accounts `member_profiles` knows: a list shows them without asking
/// Discord about each line.
pub struct WrittenAccounts(HashMap<String, (Option<String>, Option<String>)>);

impl WrittenAccounts {
    pub fn is_known(&self, user_id: &str) -> bool {
        self.0.contains_key(user_id)
    }

    /// The name of the account, when it is written.
    pub fn name(&self, user_id: &str) -> Option<&str> {
        let (name, _) = self.0.get(user_id)?;
        name.as_deref().filter(|name| !name.is_empty())
    }

    /// The picture written, else the one Discord draws. `None` for who has no
    /// Discord account: they wrote from the web or by e-mail.
    pub fn picture(&self, user_id: &str) -> Option<String> {
        if user_id.is_empty() || !user_id.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let written = self.0.get(user_id).and_then(|(_, picture)| picture.clone());
        Some(written.unwrap_or_else(|| usual_picture(user_id)))
    }
}

/// What the database alone tells of `user_ids`, the pictures in `size` pixels.
pub async fn written_accounts(
    db: &ADb,
    data_id: &str,
    user_ids: &[&str],
    size: u16,
) -> Result<WrittenAccounts, DbErr> {
    if user_ids.is_empty() {
        return Ok(WrittenAccounts(HashMap::new()));
    }
    let rows: Vec<(String, Option<String>, Option<String>)> = profile::Entity::find()
        .select_only()
        .columns([
            profile::Column::UserId,
            profile::Column::Username,
            profile::Column::AvatarUrl,
        ])
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::UserId.is_in(user_ids.iter().copied()))
        .into_tuple()
        .all(db)
        .await?;
    let accounts = rows.into_iter().map(|(user_id, name, picture)| {
        let picture = picture.filter(|address| !address.is_empty());
        let picture = picture.map(|address| resized(address, size));
        (user_id, (name, picture))
    });
    Ok(WrittenAccounts(accounts.collect()))
}

/// What is known of `user_ids` on the server, by identifier. Someone neither
/// the bot nor Discord knows there is left out.
pub async fn known_members(
    db: &ADb,
    guild_id: &str,
    user_ids: &[&str],
    size: u16,
) -> Result<HashMap<String, Known>, DbErr> {
    if user_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let data_id = data_server(db, guild_id).await;
    // The servers of a network share the line of a member: the day it gives
    // may be about another one, and doesn't count.
    let is_alone = data_id == guild_id;
    let profiles: Vec<Written> = profile::Entity::find()
        .select_only()
        .columns([
            profile::Column::UserId,
            profile::Column::DisplayName,
            profile::Column::GlobalName,
            profile::Column::Username,
            profile::Column::AvatarUrl,
            profile::Column::GuildLeftAt,
        ])
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::UserId.is_in(user_ids.iter().copied()))
        .into_tuple()
        .all(db)
        .await?;
    let mut known: HashMap<String, Known> = profiles
        .into_iter()
        .map(|(user_id, on_server, global, account, picture, left_at)| {
            let written = |name: Option<String>| name.filter(|name| !name.is_empty());
            let who = Known {
                is_here: !(is_alone && left_at.is_some()),
                shown: written(on_server).or(written(global)),
                account: written(account),
                picture: picture.map(|address| resized(address, size)),
            };
            (user_id, who)
        })
        .collect();

    let unknown: Vec<&str> = user_ids
        .iter()
        .copied()
        .filter(|user_id| {
            known
                .get(*user_id)
                .is_none_or(|who| who.is_here && (who.shown.is_none() || who.account.is_none()))
        })
        .take(most_asked())
        .collect();
    for user_id in unknown {
        // Kept for a moment and asked at Discord's pace (`server::member`).
        let Ok(asked) = server::member(guild_id, user_id).await else {
            break;
        };
        if let Some(member) = (*asked).as_ref() {
            let who = Known {
                is_here: true,
                shown: Some(member.shown_name().to_string()),
                account: Some(member.user.username.clone()),
                picture: avatar_of(guild_id, member, size),
            };
            known.insert(user_id.to_string(), who);
        }
    }
    Ok(known)
}
