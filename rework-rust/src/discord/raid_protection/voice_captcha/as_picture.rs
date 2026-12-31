//! The picture, for who can't hear their code.
// Bot: captchaService.ts, `deliverImageCaptcha`.
use runique::prelude::{Set, tracing};

use crate::{
    captcha::{Captcha, challenge, outcome, sessions},
    refused,
};
use base_discord::server_content::server;
use discord_shared::failures::Failed;
use entities_protection::captcha_session::{ActiveModel, Model as Session};

/// Shows the same code on a picture, with all the time to answer. `false` when the
/// challenge was over meanwhile.
pub async fn show(captcha: &Captcha<'_>, session: &Session) -> Result<bool, Failed> {
    // The message is forgotten before it is removed: it would be posted again.
    let changes = ActiveModel {
        mode: Set(sessions::IMAGE.to_string()),
        awaiting_turn: Set(false),
        message_id: Set(None),
        expires_at: Set(captcha.ends_at()),
        ..<ActiveModel as Default>::default()
    };
    if !sessions::change(captcha.db(), session, changes).await? {
        return Ok(false);
    }
    outcome::remove_challenge(captcha, session).await;
    let shown = Session {
        mode: sessions::IMAGE.to_string(),
        ..session.clone()
    };
    challenge::send(captcha, &shown).await?;
    Ok(true)
}

/// Shows it to a member of the line, if they are still there and still have to answer.
pub(super) async fn show_to(captcha: &Captcha<'_>, user_id: &str) {
    let shown = async {
        let guild_id = captcha.guild_id();
        let Some(session) = super::to_hear(captcha, user_id).await? else {
            return Ok(());
        };
        let member = server::ask_member(guild_id, user_id).await;
        if member.map_err(refused)?.is_some() {
            show(captcha, &session).await?;
        }
        Ok::<_, Failed>(())
    };
    if let Err(failure) = shown.await {
        let guild_id = captcha.guild_id();
        tracing::error!(%failure, guild_id, user_id, "captcha vocal non remplacé par l'image");
    }
}
