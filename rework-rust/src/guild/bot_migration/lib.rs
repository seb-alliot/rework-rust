//! `/api/dashboard/guilds/{guild_id}/migration`: taking over what the other bots of a
//! server do. Who they are, what Discord shows of their work, and writing in Kotbo what
//! the staff ticks. Nothing is written before that.
// Bot: api/routes/dashboard/migration.ts, botMigrationService.ts, botRegistry.ts and
// botMessageInspector.ts.
mod bots;
mod findings;
mod found_ids;
mod manual_steps;
mod messages;
mod patterns;
mod routes;
mod scan;
mod taking_over;

pub use found_ids::{candidates_in, record_filled};
pub use routes::routes;
pub use scan::plan_for;
pub use taking_over::{Done, take_over};

use runique::{prelude::*, translation::t};

use base_discord::server_content::server::{self, Member, Server};
use base_web::response::Failure;
use guild_core::access::InGuild;

fn refused(status: StatusCode, key: &str) -> Failure {
    Failure::refused(status, &t(key))
}

fn check_admin(member: &InGuild) -> Result<(), Failure> {
    if member.access.can_manage_settings() {
        Ok(())
    } else {
        Err(refused(StatusCode::FORBIDDEN, "api.forbidden"))
    }
}

/// The server for an administrator, `None` without Kotbo in it; refuses the others.
async fn server_for(member: &InGuild) -> Result<Arc<Option<Server>>, Failure> {
    check_admin(member)?;
    Ok(server::server(&member.guild_id).await?)
}

fn discord_server_not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.discord_server_not_found")
}

/// What a scan reads of the server.
#[derive(Clone, Copy)]
struct Site<'a> {
    server: &'a Server,
    /// None when Discord didn't give them: what needs them is then not found.
    members: &'a [Member],
    /// Kotbo itself.
    own_id: &'a str,
}
