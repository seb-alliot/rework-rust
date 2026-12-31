//! `/verify/{guild_id}/{token}`: where a newcomer proves who they are before
//! they get into a server, with the link the bot sent them. Its script reads
//! the session at `/api/verify/{guild_id}/{token}`, then sends the newcomer to
//! Discord or checks a captcha; the answer comes back in the address.
mod texts;

use runique::{axum::extract::Request, prelude::*};

use super::{is_plain, rendered};
use base_writing::format::is_discord_id;
use frontend::link_preview;
use tools::writing::{kept_texts::kept_texts, translated_texts::Texts};

const TEMPLATE: &str = "pages/verification.html";

/// What the script says.
const SAID: &[&str] = &[
    "vfy_err_expired",
    "vfy_err_generic",
    "vfy_err_link",
    "vfy_err_network",
    "vfy_err_oauth",
    "vfy_err_oauth_config",
    "vfy_err_params",
    "vfy_err_result",
    "vfy_err_session",
    "vfy_err_state",
    "vfy_err_user",
    "vfy_expired",
    "vfy_expires_in",
    "vfy_time_left",
];

#[derive(Deserialize)]
pub struct InPath {
    guild_id: String,
    token: String,
}

/// What `pages/verification.html` shows.
#[derive(Serialize)]
struct VerificationPage {
    guild_id: String,
    token: String,
    said: &'static Texts,
    text: &'static Texts,
}

pub async fn verification(
    Path(InPath { guild_id, token }): Path<InPath>,
    request: Request,
) -> Response {
    show_verification(guild_id, token, request).await
}

/// `/verify?error=…`: where Discord's answer comes back when it names no
/// session. The Svelte dashboard had no page at this address.
pub async fn verification_refused(request: Request) -> Response {
    show_verification(String::new(), String::new(), request).await
}

async fn show_verification(guild_id: String, token: String, request: Request) -> Response {
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => *request,
    };
    // They become parts of an address. A wrong link is told in the page.
    let (guild_id, token) = if is_discord_id(&guild_id) && is_plain(&token) {
        (guild_id, token)
    } else {
        (String::new(), String::new())
    };
    let page = VerificationPage {
        guild_id,
        token,
        said: kept_texts(SAID),
        text: kept_texts(texts::TEXTS),
    };
    rendered(request, TEMPLATE, "verification", &page).await
}
