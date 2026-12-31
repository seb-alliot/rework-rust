//! Why a sanction wasn't given, and what the moderator is told of it.
use runique::{
    prelude::{DbErr, StatusCode, tracing},
    translation::Lang,
};

use base_discord::{DiscordError, Refusal, requests::messages::Embed};
use base_web::response::Failure;
use discord_shared::{checks::failures::Failed, screens::embeds};
use guild_moderation::bot_texts::said;

pub enum Stopped {
    /// Under this title, the name of a text, for this reason.
    Refused {
        title: &'static str,
        why: String,
    },
    /// For this reason, under the usual title.
    Told(String),
    Broken(Failed),
}

impl Stopped {
    /// `title` and `why` are the names of their texts.
    pub fn refused(lang: Lang, title: &'static str, why: &str) -> Self {
        let why = said(lang, why, &[]);
        Self::Refused { title, why }
    }

    /// What is shown of it: `usual_title`, then `usual_reason` for what nothing precise can
    /// be said of.
    pub async fn shown(self, lang: Lang, usual_title: &str, usual_reason: &str) -> Embed {
        let (title, why) = match self {
            Self::Refused { title, why } => (title, why),
            Self::Told(why) => (usual_title, why),
            Self::Broken(failure) => {
                tracing::error!(%failure, "sanction non appliquée");
                let unexpected = Failed::Undelivered("").told();
                let why = match failure.told() {
                    told if told == unexpected => said(lang, usual_reason, &[]),
                    told => told.to_string(),
                };
                (usual_title, why)
            }
        };
        embeds::failure(lang, &said(lang, title, &[]), why).await
    }
}

impl From<Failed> for Stopped {
    fn from(failure: Failed) -> Self {
        Self::Broken(failure)
    }
}

impl From<DbErr> for Stopped {
    fn from(error: DbErr) -> Self {
        Self::Broken(error.into())
    }
}

/// Discord's own number was lost on the way: the status tells enough of it.
impl From<DiscordError> for Stopped {
    fn from(error: DiscordError) -> Self {
        const UNKNOWN_MEMBER: u32 = 10007;
        const MISSING_PERMISSIONS: u32 = 50013;

        let code = match error {
            DiscordError::Refused(403) => Some(MISSING_PERMISSIONS),
            DiscordError::Refused(404) => Some(UNKNOWN_MEMBER),
            _ => None,
        };
        let refusal = Refusal {
            code,
            ..error.into()
        };
        Self::Broken(refusal.into())
    }
}

impl From<Failure> for Stopped {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Db(error) => error.into(),
            Failure::Discord(error) => error.into(),
            Failure::Refused(status, said) => match said["error"].as_str() {
                Some(why) if status != StatusCode::INTERNAL_SERVER_ERROR => {
                    Self::Told(why.to_string())
                }
                _ => DbErr::Custom(format!("{status} : {said}")).into(),
            },
        }
    }
}
