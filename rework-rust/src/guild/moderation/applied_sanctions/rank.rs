//! Whom a moderator may sanction: those below them on the server, never its owner,
//! the bot nor themselves.
// Bot: members.ts, the checks of `POST /members/:userId/actions`.
use runique::{prelude::*, translation::t};

use base_discord::{
    rights::reach::{by_height, top_role},
    server_content::server::{self, Member, Server},
};
use base_web::response::Failure;

/// The server and the member, once `moderator_id` may sanction them; the member is
/// `None` when they are no longer there.
pub struct Checked {
    pub server: Arc<Option<Server>>,
    pub target: Option<Member>,
}

/// Refuses a sanction on oneself, on the bot, on the owner of the server or on somebody
/// as high as who asks. A moderator who isn't on the server themselves has no role to
/// compare, as in the bot: only the owner is out of their reach.
pub async fn check(
    guild_id: &str,
    moderator_id: &str,
    target_id: &str,
) -> Result<Checked, Failure> {
    let refused = |status, why: &str| Failure::refused(status, &t(why));
    let forbidden = |why: &str| refused(StatusCode::FORBIDDEN, why);

    let server = server::server(guild_id).await?;
    let Some(known) = (*server).as_ref() else {
        return Err(refused(
            StatusCode::NOT_FOUND,
            "api.discord_server_not_found",
        ));
    };
    if moderator_id == target_id {
        return Err(forbidden("api.sanction_oneself"));
    }
    if server::bot_id().await? == target_id {
        return Err(forbidden("api.sanction_the_bot"));
    }
    let (moderator, target) = tokio::try_join!(
        server::ask_member(guild_id, moderator_id),
        server::ask_member(guild_id, target_id),
    )?;
    if !known.belongs_to(moderator_id) {
        let is_reached = !known.belongs_to(target_id)
            && match (&moderator, &target) {
                (Some(moderator), Some(target)) => is_above(known, moderator, target),
                _ => true,
            };
        if !is_reached {
            return Err(forbidden("api.sanction_above_rank"));
        }
    }
    Ok(Checked { server, target })
}

fn is_above(server: &Server, moderator: &Member, target: &Member) -> bool {
    match (top_role(server, moderator), top_role(server, target)) {
        (Some(own), Some(theirs)) => by_height(own, theirs).is_gt(),
        _ => false,
    }
}
