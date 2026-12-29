//! What a toxic message, or a toxic nickname, costs its author once the staff confirmed
//! it, as the settings of AegisAI say.
// Bot: aegisActions.ts, `sanctionAuthor`, `moderateNickname`.
use runique::chrono::TimeDelta;
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use base_discord::{
    members::nickname_and_voice::rename, rights::reach::BotReach, server_content::server,
};
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_protection::aegis_config;
use guild_moderation::{
    applied_sanctions::{Deed, Order, Person, Reach, apply},
    bot_texts::said,
};

/// What Discord takes for a nickname.
const LONGEST_NICKNAME: usize = 32;

/// What was done, as a detection keeps it.
pub(super) struct Done {
    pub action: String,
    pub sanction_id: Option<String>,
}

pub(super) struct Judged<'a> {
    pub db: &'a ADb,
    pub guild_id: &'a str,
    pub author_id: &'a str,
    pub reason: &'a str,
    pub moderator: &'a Person,
}

/// What the settings give to the author, beside the message removed.
pub(super) fn deed_of(config: &aegis_config::Model) -> Option<Deed> {
    match config.auto_action.as_str() {
        "DELETE_AND_WARN" => Some(Deed::Warn {
            weight: Some(config.warn_weight),
        }),
        "DELETE_AND_TIMEOUT" => Some(Deed::TimeOut {
            lasts: TimeDelta::minutes(config.timeout_minutes.into()),
        }),
        _ => None,
    }
}

impl Judged<'_> {
    /// Sanctions the author. One that couldn't be is logged: the decision holds.
    pub async fn sanction(&self, deed: Option<Deed>, evidence_links: &[String]) -> Done {
        let nothing = Done {
            action: "DELETE".to_string(),
            sanction_id: None,
        };
        let Some(deed) = deed else {
            return nothing;
        };
        let given = async {
            let author = server::ask_member(self.guild_id, self.author_id).await?;
            // Who left can be warned, not silenced.
            if author.is_none() && matches!(deed, Deed::TimeOut { .. }) {
                return Ok(None);
            }
            let target = author
                .as_ref()
                .map_or_else(|| Person::new(self.author_id, self.author_id), Person::from);
            let order = Order {
                guild_id: self.guild_id,
                target: &target,
                moderator: self.moderator,
                reason: self.reason,
                reason_on_discord: None,
                evidence_links,
                reach: Reach::Everywhere,
            };
            Ok::<_, Failure>(Some(apply(self.db, order, deed).await?))
        };
        match given.await {
            Ok(Some(sanction)) => Done {
                action: if matches!(deed, Deed::TimeOut { .. }) {
                    "TIMEOUT".to_string()
                } else {
                    "WARN".to_string()
                },
                sanction_id: sanction.map(|sanction| sanction.id),
            },
            Ok(None) => nothing,
            Err(error) => {
                let (guild_id, author_id) = (self.guild_id, self.author_id);
                tracing::warn!(?error, guild_id, author_id, "sanction AegisAI impossible");
                nothing
            }
        }
    }

    /// Replaces the nickname, then sanctions as for a message; tells whether it was
    /// replaced.
    pub async fn replace_nickname(&self, deed: Option<Deed>, lang: Lang) -> (Done, bool) {
        let renamed = async {
            let Some(author) = server::ask_member(self.guild_id, self.author_id).await? else {
                return Ok(false);
            };
            if !BotReach::on(self.guild_id).await?.may_rename(&author) {
                return Ok(false);
            }
            let name = said(lang, "nickmod_safe_nickname", &[]);
            let name = cut_text(name.trim(), LONGEST_NICKNAME);
            rename(self.guild_id, self.author_id, Some(name), self.reason).await?;
            Ok::<_, Failure>(true)
        };
        let is_renamed = renamed.await.unwrap_or_else(|error| {
            let (guild_id, author_id) = (self.guild_id, self.author_id);
            tracing::warn!(?error, guild_id, author_id, "pseudo toxique non remplacé");
            false
        });
        let done = self.sanction(deed, &[]).await;
        let action = match done.action.as_str() {
            "DELETE" if is_renamed => "NICKNAME_RESET".to_string(),
            "DELETE" => "ALERT".to_string(),
            given => format!("NICKNAME_{given}"),
        };
        (Done { action, ..done }, is_renamed)
    }
}
