//! Who arrives or boosts, and where.
use runique::prelude::{
    AEngine, Arc, Serialize,
    serde_json::{self, json},
    tracing,
};
use twilight_model::user::User;

use base_discord::server_content::server::{self, Member, Server};

/// A member of a server, as they were when it happened.
#[derive(Clone)]
pub struct Newcomer {
    pub engine: AEngine,
    pub guild_id: String,
    pub member: Arc<Member>,
    server: Arc<Option<Server>>,
}

impl Newcomer {
    /// `None` when Discord doesn't show the server.
    pub async fn on(engine: &AEngine, guild_id: &str, member: &Arc<Member>) -> Option<Self> {
        match server::server(guild_id).await {
            Ok(server) if server.is_some() => Some(Self {
                engine: engine.clone(),
                guild_id: guild_id.to_string(),
                member: member.clone(),
                server,
            }),
            Ok(_) => None,
            Err(error) => {
                tracing::error!(%error, guild_id, user_id = member.id(), "serveur illisible, accueil abandonné");
                None
            }
        }
    }

    pub fn user_id(&self) -> &str {
        self.member.id()
    }

    pub fn server(&self) -> &Server {
        (*self.server)
            .as_ref()
            .expect("a newcomer is only made on a server that was read")
    }

    /// The channel of the settings, when messages can be posted there.
    pub fn channel<'a>(&self, chosen: Option<&'a str>) -> Option<&'a str> {
        let id = chosen.filter(|id| !id.is_empty())?;
        let channel = self.server().channel(id)?;
        channel.takes_messages().then_some(id)
    }
}

/// The `member` an event describes, as everywhere else.
pub fn described(member: &impl Serialize) -> Option<Member> {
    serde_json::from_value(serde_json::to_value(member).ok()?).ok()
}

/// Who left, by the name of their account: nothing else of them is known any more.
pub fn departed(user: &User) -> Option<Member> {
    described(&json!({
        "nick": null,
        "roles": [],
        "user": { "id": user.id, "username": user.name },
    }))
}
