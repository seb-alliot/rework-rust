//! What a graph names, found again on Discord: it only carries what a role or a channel was
//! when it went through a wire. What was made since the run started is missing from the
//! server it knows, and is asked for.
use runique::prelude::{Arc, serde_json::Value};

use crate::{
    effects::{Around, Inputs, Refused},
    values::{ChannelValue, MessageValue, RoleValue},
};
use base_discord::{
    DiscordError, Refusal,
    server_content::{
        channels,
        server::{self, Channel, Role, Server, kind},
    },
};
use base_writing::format::is_discord_id;

/// What comes in the port `port` of an action, null when it is empty.
pub fn given<'a>(inputs: &'a Inputs, port: &str) -> &'a Value {
    inputs.get(port).unwrap_or(&Value::Null)
}

/// A channel or a thread of the server.
pub struct Place {
    pub id: String,
    pub name: String,
    pub kind: u8,
    parent_id: Option<String>,
}

impl Place {
    fn of(channel: &Channel) -> Self {
        Self {
            id: channel.id.clone(),
            name: channel.name.clone(),
            kind: channel.kind,
            parent_id: channel.parent_id().map(str::to_string),
        }
    }

    pub fn is_thread(&self) -> bool {
        matches!(
            self.kind,
            kind::ANNOUNCEMENT_THREAD | kind::PUBLIC_THREAD | kind::PRIVATE_THREAD
        )
    }

    /// Whether threads are opened in it, on a message or alone.
    pub fn takes_threads(&self) -> bool {
        matches!(self.kind, kind::TEXT | kind::ANNOUNCEMENT)
    }

    /// The channel whose rules it follows, `None` for a thread Discord doesn't place.
    pub fn ruled_by(&self) -> Option<&str> {
        if self.is_thread() {
            self.parent_id.as_deref()
        } else {
            Some(&self.id)
        }
    }

    /// As it goes through a wire.
    pub fn value(self, server: &Server) -> ChannelValue {
        let parent = self.parent_id.as_deref().and_then(|id| server.channel(id));
        ChannelValue {
            category_name: parent.map(|parent| parent.name.clone()),
            id: self.id,
            name: self.name,
        }
    }
}

/// The role `id`, `None` when it is gone.
pub async fn role(around: &Around<'_>, id: &str) -> Option<RoleValue> {
    if id.is_empty() {
        return None;
    }
    if let Some(role) = role_on(around.server, id) {
        return Some(role_value(role));
    }
    let since = server_since(around.here, Made::Role(id)).await?;
    role_on((*since).as_ref()?, id).map(role_value)
}

pub fn role_value(role: &Role) -> RoleValue {
    RoleValue {
        id: role.id.clone(),
        name: role.name.clone(),
    }
}

/// The channel or the thread `id`, as it goes through a wire.
pub async fn channel(around: &Around<'_>, id: &str) -> Option<ChannelValue> {
    let place = place(around, id).await?;
    Some(place.value(around.server))
}

/// The channel or the thread `id`, `None` when it is gone or on another server.
pub async fn place(around: &Around<'_>, id: &str) -> Option<Place> {
    if let Some(channel) = around.server.channel(id) {
        return Some(Place::of(channel));
    }
    let found = channels::read(id).await.ok()??;
    (found.guild_id.as_deref() == Some(around.here)).then_some(Place {
        id: found.id,
        name: found.name,
        kind: found.kind,
        parent_id: found.parent_id,
    })
}

/// [`place`], where messages are posted only.
async fn place_to_write(around: &Around<'_>, id: &str) -> Option<Place> {
    let place = place(around, id).await;
    place.filter(|place| kind::takes_messages(place.kind))
}

/// The channel given to an action.
pub async fn given_place(around: &Around<'_>, given: &Value) -> Result<Place, Refused> {
    const WHAT: &str = "Salon";

    let Some(channel) = ChannelValue::read(given) else {
        return Err(Refused::of(WHAT, "entrée absente ou invalide"));
    };
    place_to_write(around, &channel.id).await.ok_or_else(|| {
        let name = channel.name;
        let why = format!("{name} est introuvable ou n'accepte pas de message");
        Refused::of(WHAT, why)
    })
}

/// The message given to `action`, not read again, and its channel.
pub async fn given_message(
    around: &Around<'_>,
    given: &Value,
    action: &str,
) -> Result<(Place, MessageValue), Refused> {
    let Some(message) = MessageValue::read(given) else {
        return Err(Refused::of(action, "message absent ou invalide"));
    };
    match place_to_write(around, &message.channel_id).await {
        Some(place) => Ok((place, message)),
        None => Err(Refused::of(action, "le salon du message est introuvable")),
    }
}

/// Something made while a run was under way.
#[derive(Clone, Copy)]
pub enum Made<'a> {
    Role(&'a str),
    Channel(&'a str),
}

impl Made<'_> {
    fn is_on(self, server: &Server) -> bool {
        match self {
            Self::Role(id) => role_on(server, id).is_some(),
            Self::Channel(id) => server.channel(id).is_some(),
        }
    }
}

/// The server with what was `made` on it: as last read when that is recent enough, else
/// asked again. `None` when Discord doesn't answer.
pub async fn server_since(guild_id: &str, made: Made<'_>) -> Option<Arc<Option<Server>>> {
    let (Made::Role(id) | Made::Channel(id)) = made;
    let kept = server::server(guild_id).await.ok()?;
    let is_enough = (*kept).as_ref().is_some_and(|server| made.is_on(server));
    if is_enough || !is_discord_id(id) {
        return Some(kept);
    }
    server::read_again(guild_id).await.ok()
}

pub fn role_on<'a>(server: &'a Server, id: &str) -> Option<&'a Role> {
    server.roles.iter().find(|role| role.id == id)
}

/// A failure of Discord, as a run keeps it.
pub fn by_discord(error: DiscordError) -> Refused {
    Refusal::from(error).into()
}
