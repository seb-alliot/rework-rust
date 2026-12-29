//! What a page writes on another server than its own: the team of a server of the network,
//! an absence or a resignation told of in the inbox. The member passes the gate of that
//! server, as if they had sent it from there.
use runique::{axum::http::request::Parts, prelude::*};

use super::{bot_requests::api_of, member_visit::Visit};
use base_web::response::Failure;
use guild_core::access::{InGuild, Own};

impl Visit {
    /// The member on `guild_id`, about to send `method` at `path` of its API; refused
    /// unless they may change its settings.
    pub async fn writing_on(
        &self,
        guild_id: &str,
        method: Method,
        path: &str,
    ) -> Result<InGuild, Failure> {
        let Extension(engine) = self.engine();
        let sent = self.sent_to(guild_id, method, path);
        self.member.writing_on(&engine, guild_id, &sent).await
    }

    /// The same for a route that checks by itself what the member may write.
    pub async fn own_writing_on(
        &self,
        guild_id: &str,
        method: Method,
        path: &str,
    ) -> Result<Own, Failure> {
        let Extension(engine) = self.engine();
        let sent = self.sent_to(guild_id, method, path);
        self.member.own_writing_on(&engine, guild_id, &sent).await
    }

    fn sent_to(&self, guild_id: &str, method: Method, path: &str) -> Parts {
        let mut sent = self.parts.clone();
        sent.method = method;
        if let Ok(address) = api_of(guild_id, path).parse() {
            sent.uri = address;
        }
        sent
    }
}
