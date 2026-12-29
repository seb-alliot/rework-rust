//! What a member gets in private about their appeals.
use std::borrow::Cow;

use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use crate::bot_texts::said;
use base_discord::server_content::server;
use guild_core::language;
use member_notifications::{
    kinds::{APPEAL_UPDATED, Kind, SANCTION_CONTESTED, SANCTION_NOTICE, VERIFICATION_NOTICE},
    sending::{Notice, Severity, Ways, send_and_see, send_or_log},
};

/// Which of these messages it is.
#[derive(Clone, Copy)]
pub enum About {
    /// A sanction just given, or about to be.
    Sanction,
    /// What becomes of an appeal.
    Appeal,
    Verification,
}

impl About {
    fn kind_and_title(self) -> (&'static Kind, &'static str) {
        match self {
            Self::Sanction => (&SANCTION_NOTICE, "bot.y6_appeal_dm_title_notice"),
            Self::Appeal => (&APPEAL_UPDATED, "bot.y6_appeal_dm_title_update"),
            Self::Verification => (&VERIFICATION_NOTICE, "bot.y6_appeal_dm_title_verification"),
        }
    }
}

/// The server, as its messages call it.
pub struct Sender<'a> {
    pub guild_id: &'a str,
    pub name: String,
    pub lang: Lang,
}

impl<'a> Sender<'a> {
    pub async fn of(db: &ADb, guild_id: &'a str) -> Self {
        let lang = language::spoken_on(db, guild_id).await;
        let server = server::server(guild_id).await.ok();
        let name = match server.as_deref().and_then(Option::as_ref) {
            Some(server) => server.name.clone(),
            None => said(lang, "y6_appeal_this_server", &[]),
        };
        Self {
            guild_id,
            name,
            lang,
        }
    }

    /// Writes to the member, and says whether they got it.
    pub async fn write(&self, db: &ADb, user_id: &str, about: About, message: &str) -> bool {
        let (kind, title) = about.kind_and_title();
        let title: Cow<'static, str> = self.lang.get(title);
        let notice = self.notice(user_id, kind, &title, message);
        match send_and_see(db, notice).await {
            Ok(is_received) => is_received,
            Err(error) => {
                tracing::warn!(%error, user_id, "message d'appel non envoyé");
                false
            }
        }
    }

    /// Writes to a moderator that a sanction they gave is contested.
    pub async fn write_to_moderator(&self, db: &ADb, user_id: &str, message: &str) {
        let title = self.lang.get("bot.y6_appeal_dm_title_contested");
        let notice = self.notice(user_id, &SANCTION_CONTESTED, &title, message);
        send_or_log(db, notice, Ways::default()).await;
    }

    fn notice<'b>(
        &'b self,
        user_id: &'b str,
        kind: &'static Kind,
        title: &'b str,
        message: &'b str,
    ) -> Notice<'b> {
        Notice {
            guild_id: self.guild_id,
            user_id,
            kind,
            title,
            message,
            severity: Severity::Info,
            link: None,
            actor_id: None,
            data: None,
        }
    }
}
