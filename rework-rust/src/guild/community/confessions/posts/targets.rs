//! What a button is about: a confession, or one of its replies.
use runique::{prelude::*, translation::Lang};

use base_database::data_server::data_server;
use base_writing::bot_texts::said_with;
use entities_community_life::{confession, confession_reply as reply};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Confession,
    Reply,
}

/// As the buttons name it: `c:{id}`, `r:{id}`.
#[derive(Clone)]
pub struct Target {
    pub kind: Kind,
    pub id: String,
}

impl Target {
    pub fn confession(id: impl Into<String>) -> Self {
        Self {
            kind: Kind::Confession,
            id: id.into(),
        }
    }

    pub fn reply(id: impl Into<String>) -> Self {
        Self {
            kind: Kind::Reply,
            id: id.into(),
        }
    }

    /// Reads `c:{id}` or `r:{id}`.
    pub fn read(written: &str) -> Option<Self> {
        let (kind, id) = written.split_once(':')?;
        if id.is_empty() {
            return None;
        }
        match kind {
            "c" => Some(Self::confession(id)),
            "r" => Some(Self::reply(id)),
            _ => None,
        }
    }

    /// The name of the button, or of the form, that does `action` to it.
    pub fn custom_id(&self, action: &str) -> String {
        let kind = match self.kind {
            Kind::Confession => 'c',
            Kind::Reply => 'r',
        };
        format!("confess:{action}:{kind}:{}", self.id)
    }
}

/// The target, with the confession it is of.
pub struct Found {
    pub confession: confession::Model,
    /// `None` when the confession itself is the target.
    pub reply: Option<reply::Model>,
}

impl Found {
    pub fn is_reply(&self) -> bool {
        self.reply.is_some()
    }

    pub fn author_id(&self) -> &str {
        let reply = self.reply.as_ref();
        reply.map_or(&self.confession.author_id, |reply| &reply.author_id)
    }

    pub fn is_removed(&self) -> bool {
        let reply = self.reply.as_ref();
        let removed_at = reply.map_or(self.confession.deleted_at, |reply| reply.deleted_at);
        removed_at.is_some()
    }

    pub(super) fn id(&self) -> &str {
        let reply = self.reply.as_ref();
        reply.map_or(&self.confession.id, |reply| &reply.id)
    }

    pub(super) fn reply_id(&self) -> Option<String> {
        self.reply.as_ref().map(|reply| reply.id.clone())
    }

    pub(super) fn content(&self) -> &str {
        let reply = self.reply.as_ref();
        reply.map_or(&self.confession.content, |reply| &reply.content)
    }

    pub(super) fn message_id(&self) -> Option<&str> {
        let reply = self.reply.as_ref();
        let message_id = reply.map_or(&self.confession.message_id, |reply| &reply.message_id);
        message_id.as_deref()
    }

    /// Where its message is. The thread of a confession has the identifier of its message.
    pub(super) fn channel_id<'a>(&'a self, current: Option<&'a str>) -> Option<&'a str> {
        if self.is_reply() {
            self.confession.message_id.as_deref()
        } else {
            channel_of(&self.confession, current)
        }
    }

    /// How the log names it, without who wrote it.
    pub(super) fn label(&self, lang: Lang) -> String {
        let name = if self.is_reply() {
            "conf_label_reply"
        } else {
            "conf_label_confession"
        };
        let number = self.confession.number.to_string();
        said_with(lang, name, &[("number", &number)])
    }
}

/// Where a confession was posted. The oldest ones don't say it: they are in the `current`
/// channel of the server.
pub(super) fn channel_of<'a>(
    confession: &'a confession::Model,
    current: Option<&'a str>,
) -> Option<&'a str> {
    confession.channel_id.as_deref().or(current)
}

/// `None` for what isn't of the server.
pub async fn find(db: &ADb, guild_id: &str, target: &Target) -> Result<Option<Found>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let id = target.id.as_str();
    let (confession_id, reply) = match target.kind {
        Kind::Confession => (id.to_string(), None),
        Kind::Reply => {
            let reply = search!(reply::Entity => Id eq id, GuildId eq data_id.as_str())
                .first(db)
                .await?;
            let Some(reply) = reply else {
                return Ok(None);
            };
            (reply.confession_id.clone(), Some(reply))
        }
    };
    let confession = search!(
        confession::Entity =>
        Id eq confession_id.as_str(),
        GuildId eq data_id.as_str()
    )
    .first(db)
    .await?;
    Ok(confession.map(|confession| Found { confession, reply }))
}

/// The confession shown under `number`.
pub async fn numbered(db: &ADb, guild_id: &str, number: i64) -> Result<Option<Target>, DbErr> {
    let Ok(number) = i32::try_from(number) else {
        return Ok(None);
    };
    let data_id = data_server(db, guild_id).await;
    let id: Option<String> = search!(confession::Entity => GuildId eq data_id, Number eq number)
        .into_select()
        .select_only()
        .column(confession::Column::Id)
        .into_tuple()
        .one(db)
        .await?;
    Ok(id.map(Target::confession))
}
