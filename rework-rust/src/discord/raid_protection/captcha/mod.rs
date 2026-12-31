//! The captcha that keeps the newcomers behind a role until they answer it, by a code read
//! on a picture: typed in the channel, or pressed on a keypad.
//!
//! The code said in a voice channel isn't here yet: a server that chose it has the picture,
//! as when the voice can't be used.
// Bot: captchaService.ts, captchaKeypad.ts, captchaTrigger.ts, captchaReminder.ts,
// reverifyService.ts.
pub mod answers;
mod challenge;
mod chance;
pub mod decision;
pub mod deleted;
pub mod held;
mod journal;
pub mod keypad;
mod outcome;
pub mod overdue;
mod picture;
pub mod reminders;
pub mod reverify;
pub mod sessions;
pub mod start;

use runique::{chrono::TimeDelta, prelude::*, translation::Lang};

use base_database::db::now;
use base_discord::requests::messages::{self, Message};
use entities_protection::raid_protection_config::Model as Settings;
use guild_core::language;

/// A server, and how its captcha is set.
pub struct Captcha<'a> {
    pub engine: &'a AEngine,
    pub settings: &'a Settings,
    /// The one of the server.
    pub lang: Lang,
}

impl<'a> Captcha<'a> {
    pub async fn of(engine: &'a AEngine, settings: &'a Settings) -> Self {
        Self {
            engine,
            settings,
            lang: language::spoken_on(&engine.db, &settings.guild_id).await,
        }
    }

    fn db(&self) -> &'a ADb {
        &self.engine.db
    }

    fn guild_id(&self) -> &'a str {
        &self.settings.guild_id
    }

    fn channel_id(&self) -> Option<&'a str> {
        chosen(self.settings.captcha_channel_id.as_ref())
    }

    /// The role that holds the newcomers.
    fn unverified_role_id(&self) -> Option<&'a str> {
        chosen(self.settings.captcha_unverified_role_id.as_ref())
    }

    fn verified_role_id(&self) -> Option<&'a str> {
        chosen(self.settings.captcha_verified_role_id.as_ref())
    }

    /// When a challenge sent now is over.
    fn ends_at(&self) -> NaiveDateTime {
        now() + self.time_given()
    }

    fn time_given(&self) -> TimeDelta {
        TimeDelta::minutes(self.settings.captcha_timeout_minutes.into())
    }
}

fn chosen(id: Option<&String>) -> Option<&str> {
    id.map(String::as_str).filter(|id| !id.is_empty())
}

/// Says something in the channel, then takes it back.
async fn say_for(channel_id: &str, notice: Message, stays: Duration) {
    let notice_id = match messages::post(channel_id, &notice).await {
        Ok(notice_id) => notice_id,
        Err(error) => {
            tracing::debug!(%error, channel_id, "avis du captcha non posté");
            return;
        }
    };
    let channel_id = channel_id.to_string();
    tokio::spawn(async move {
        tokio::time::sleep(stays).await;
        if let Err(error) = messages::remove(&channel_id, &notice_id, "").await {
            tracing::debug!(%error, channel_id, "avis du captcha non retiré");
        }
    });
}
