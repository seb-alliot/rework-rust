//! `GET /api/user/wrapped/guilds/{guild_id}/announce`: whether the bot
//! announces the Wrapped on the server, in which channel, and whether it is
//! done. For the server's administrators.
//!
//! Choosing the channel stays with the bot: it checks it may write there.
use runique::{prelude::*, translation::t};

use crate::{access, network::data_server};
use base_auth::signed_in::SignedIn;
use base_web::{request::GuildInPath, response::Failure};
use entities_wrapped_recaps::wrapped_announcement::{Column, Entity};

/// After this many failures the bot stops trying.
const LAST_ATTEMPT: i32 = 3;

/// Whether the bot is done with a server: sent, skipped, or failed for good.
fn is_over(status: &str, attempts: i32) -> bool {
    matches!(status, "SENT" | "SKIPPED") || (status == "FAILED" && attempts >= LAST_ATTEMPT)
}

/// `GET …/announce`. The path isn't a dashboard's: the refusals are the
/// Wrapped's own.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(path): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let Some(guild_id) = path.guild_id.as_deref() else {
        let why = t("api.server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let db = &engine.db;
    let rights = access::resolve(db, guild_id, &session.user_id).await?;
    if !rights.is_some_and(access::Access::can_manage_settings) {
        let why = t("api.wrapped_admins_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }

    // The setting of a server in a network is kept on the one whose data it uses.
    let data_id = data_server(db, guild_id).await;
    let saved: Option<(bool, Option<String>, String, i32)> = search!(Entity => GuildId eq data_id)
        .into_select()
        .select_only()
        .columns([
            Column::Enabled,
            Column::ChannelId,
            Column::Status,
            Column::Attempts,
        ])
        .into_tuple()
        .one(db)
        .await?;
    // Without a line, the bot announces in the channel it picks itself.
    let (enabled, channel_id, status, attempts) =
        saved.unwrap_or((true, None, "NONE".to_string(), 0));
    Ok(Json(Answer {
        settings: Announcement {
            enabled,
            channel_id,
        },
        announced: is_over(&status, attempts),
    })
    .into_response())
}

#[derive(Serialize)]
struct Answer {
    settings: Announcement,
    announced: bool,
}

/// Whether the bot announces the Wrapped, and where.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Announcement {
    pub enabled: bool,
    pub channel_id: Option<String>,
}
