//! A challenge deleted while its session lasts is posted again: without it the member would
//! wait to be kicked, with nothing to answer.
// Bot: captchaService.ts, `republishDeletedCaptchas`.
use std::sync::{Mutex, PoisonError};

use runique::prelude::*;
use twilight_model::gateway::event::Event;

use super::{Captcha, challenge, journal, sessions};
use crate::{refused, settings};
use base_discord::server_content::server;
use discord_shared::{failures::Failed, module::Heard};
use entities_protection::{
    captcha_session::{Entity, Model as Session},
    raid_protection_config::Model as Settings,
};

/// Past it something empties the channel: posting again would never end.
const MOST_BY_SESSION: u32 = 3;
const MOST_COUNTED: usize = 5000;

pub async fn on_deletion(heard: &Heard) -> Result<(), Failed> {
    let (channel_id, message_ids) = match &heard.event {
        Event::MessageDelete(deleted) => (deleted.channel_id, vec![deleted.id.to_string()]),
        Event::MessageDeleteBulk(deleted) => {
            let ids = deleted.ids.iter().map(ToString::to_string);
            (deleted.channel_id, ids.collect())
        }
        _ => return Ok(()),
    };
    let Some(guild_id) = heard.guild_id.as_deref() else {
        return Ok(());
    };
    let db = &heard.engine.db;
    let settings = settings::recent(db, guild_id).await?;
    let channel_id = channel_id.to_string();
    let is_of_captcha =
        |settings: &&Settings| settings.captcha_channel_id.as_deref() == Some(channel_id.as_str());
    let Some(settings) = (*settings).as_ref().filter(is_of_captcha) else {
        return Ok(());
    };
    let hidden = search!(Entity =>
        GuildId eq guild_id, Status eq sessions::PENDING, MessageId in (message_ids))
    .all(db)
    .await?;
    if hidden.is_empty() {
        return Ok(());
    }
    let captcha = Captcha::of(&heard.engine, settings).await;
    for session in hidden {
        post_again(&captcha, &session).await?;
    }
    Ok(())
}

async fn post_again(captcha: &Captcha<'_>, session: &Session) -> Result<(), Failed> {
    if count(&session.id) > MOST_BY_SESSION {
        const PROBLEM: &str = "Les messages du captcha sont supprimés dès leur envoi : vérifie qu'aucun bot ne nettoie le salon de vérification.";
        journal::report(captcha, PROBLEM.to_string()).await;
        return Ok(());
    }
    let (guild_id, user_id) = (session.guild_id.as_str(), session.user_id.as_str());
    let member = server::ask_member(guild_id, user_id).await;
    if member.map_err(refused)?.is_none() {
        return Ok(());
    }
    sessions::set_message(captcha.db(), &session.id, None).await?;
    challenge::send(captcha, session).await?;
    tracing::info!(guild_id, user_id, "captcha supprimé, posté de nouveau");
    Ok(())
}

/// How many times the challenge was deleted, this one included.
fn count(session_id: &str) -> u32 {
    static DELETED: LazyLock<Mutex<HashMap<String, u32>>> = LazyLock::new(Mutex::default);

    let mut deleted = DELETED.lock().unwrap_or_else(PoisonError::into_inner);
    if deleted.len() > MOST_COUNTED {
        deleted.clear();
    }
    let times = deleted.entry(session_id.to_string()).or_default();
    *times += 1;
    *times
}
