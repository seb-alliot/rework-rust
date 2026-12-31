//! A member and their account, as Discord describes them.
use base_writing::sent_values::Filled;
use runique::prelude::{DateTime, Deserialize, Serialize, Utc};

#[derive(Deserialize, Serialize)]
pub struct Member {
    pub nick: Option<String>,
    /// The hash of the picture chosen for this server, when there is one.
    #[serde(default)]
    pub avatar: Option<String>,
    /// The same for their banner.
    #[serde(default)]
    pub banner: Option<String>,
    roles: Vec<String>,
    /// Since when the member boosts the server, when they do.
    #[serde(default)]
    pub premium_since: Option<String>,
    /// Since when the member is on the server.
    #[serde(default)]
    pub joined_at: Option<String>,
    /// Until when the member is silenced; a date gone by once they may speak again.
    #[serde(default)]
    pub communication_disabled_until: Option<String>,
    /// Discord's marks on them. An event of the gateway only gives those `twilight-model`
    /// knows: ask Discord for the member to have them all.
    #[serde(default)]
    pub flags: u64,
    pub user: User,
}

/// A Discord account.
#[derive(Deserialize, Serialize)]
pub struct User {
    pub id: String,
    #[serde(default)]
    pub username: String,
    /// The four digits after the name, "0" for an account that has none left.
    #[serde(default)]
    pub discriminator: String,
    #[serde(default)]
    pub global_name: Option<String>,
    /// The hash of its picture.
    #[serde(default)]
    pub avatar: Option<String>,
    /// The hash of its banner, which Discord only gives with the account alone
    /// ([`super::ask_user`]).
    #[serde(default)]
    pub banner: Option<String>,
    /// The colour behind its name, given with the account alone too.
    #[serde(default)]
    pub accent_color: Option<i32>,
    #[serde(default)]
    pub bot: bool,
    /// The marks shown on its profile, one by bit.
    #[serde(default)]
    pub public_flags: u64,
    #[serde(default)]
    primary_guild: Option<PrimaryGuild>,
}

/// The server whose tag an account shows next to its name.
#[derive(Deserialize, Serialize)]
struct PrimaryGuild {
    identity_guild_id: Option<String>,
    identity_enabled: Option<bool>,
    tag: Option<String>,
    badge: Option<String>,
}

impl User {
    /// The name that tells the account from all the others.
    pub fn tag(&self) -> String {
        match self.discriminator.as_str() {
            "" | "0" => self.username.clone(),
            digits => format!("{}#{digits}", self.username),
        }
    }

    /// The tag shown next to the name, with its server and its badge; `None`
    /// for an account that shows none.
    pub fn server_tag(&self) -> Option<(&str, &str, Option<&str>)> {
        let shown = self.primary_guild.as_ref()?;
        let guild_id = shown.identity_guild_id.as_deref()?;
        let tag = shown.tag.filled()?;
        (shown.identity_enabled == Some(true)).then_some((guild_id, tag, shown.badge.as_deref()))
    }
}

impl Member {
    pub fn id(&self) -> &str {
        &self.user.id
    }

    /// The name the member shows on the server: the one chosen there, else
    /// the account's.
    pub fn shown_name(&self) -> &str {
        let chosen = [self.nick.as_deref(), self.user.global_name.as_deref()];
        chosen
            .into_iter()
            .flatten()
            .find(|name| !name.is_empty())
            .unwrap_or(&self.user.username)
    }

    /// Without the one everybody has.
    pub fn role_ids(&self) -> impl Iterator<Item = &str> {
        self.roles.iter().map(String::as_str)
    }

    /// Whether the member can't speak for now.
    pub fn is_silenced(&self) -> bool {
        let until = self.communication_disabled_until.as_deref();
        until
            .and_then(|until| DateTime::parse_from_rfc3339(until).ok())
            .is_some_and(|until| until > Utc::now())
    }

    pub fn has_role(&self, role_id: &str) -> bool {
        self.roles.iter().any(|role| role == role_id)
    }
}
