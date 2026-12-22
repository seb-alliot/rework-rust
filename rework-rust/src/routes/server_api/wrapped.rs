//! `/api/user/wrapped/guilds/{guild_id}/*`: what a server announces of its
//! Wrapped, and the public link a member takes back. Their status is routed
//! with the signed-in user's own reads.
use crate::{bot::relay::forward_to_bot, guild::wrapped::announcement, user::wrapped_share};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        // Choosing the channel checks the bot may write there.
        "/api/user/wrapped/guilds/{guild_id}/announce" => get(announcement::read).put(forward_to_bot), name = "wrapped_announcement",
        // Sharing computes a Wrapped never opened yet: the bot's.
        "/api/user/wrapped/guilds/{guild_id}/me/share" => delete(wrapped_share::revoke).post(forward_to_bot), name = "wrapped_share",
    }
}
