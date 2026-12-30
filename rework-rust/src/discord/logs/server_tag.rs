//! The tag of a server a member shows beside their name, told when it changes. Only the
//! TypeScript bot looks for these changes (`serverTagService.ts`): its automations and its
//! filter of the tags wait for them too. It keeps the new tag on the profile, then says so
//! here.
use runique::{
    prelude::{
        serde_json::{self, Value},
        *,
    },
    translation::Lang,
};

use crate::{
    LOGS,
    journal::{
        self, Entry, Who,
        lines::{self, Line},
    },
    known_names,
    members::profiles,
    messages::{case_button, lang_of},
};
use base_database::db::now;
use base_discord::requests::messages::Embed;
use base_writing::format::iso_date;
use discord_shared::{failures::Failed, language::said, module::Request, servers};

const OWN: u32 = 0x2a_9d8f;
const OTHER: u32 = 0x58_65f2;
const REMOVED: u32 = 0xe7_6f51;

#[derive(Deserialize)]
struct Shown {
    tag: String,
    /// The name of the server it is of, else its identifier.
    server: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Changed {
    user_id: String,
    user_tag: String,
    /// `None` when no tag was shown.
    old: Option<Shown>,
    new: Option<Shown>,
    /// The picture of the new tag, else of the old one.
    badge_url: Option<String>,
    /// Whether the new tag is the one of the server itself.
    is_own_guild: bool,
}

pub async fn on_change(request: &Request) -> Result<Value, Failed> {
    let Request {
        engine,
        guild_id,
        body,
    } = request;
    let changed: Changed = serde_json::from_value(body.clone()).map_err(|error| {
        tracing::error!(%error, guild_id, "changement de tag illisible");
        Failed::Undelivered("changement de tag illisible")
    })?;
    let guild: u64 = guild_id
        .parse()
        .map_err(|_| Failed::Undelivered("serveur d'un changement de tag illisible"))?;
    if !servers::ran_lately(engine, guild_id, LOGS).await? {
        return Ok(Value::Null);
    }
    let tags = (
        changed.old.as_ref().map(|old| old.tag.as_str()),
        changed.new.as_ref().map(|new| new.tag.as_str()),
    );
    let kept = profiles::note_tag(&engine.db, guild_id, &changed.user_id, tags).await;
    if let Err(error) = kept {
        tracing::warn!(%error, guild_id, "historique du tag non enregistré");
    }
    changed.tell(&engine.db, guild).await;
    Ok(Value::Null)
}

impl Changed {
    async fn tell(self, db: &ADb, guild: u64) {
        let lang = lang_of(db, guild).await;
        let (old, new) = (
            named(lang, self.old.as_ref()),
            named(lang, self.new.as_ref()),
        );
        let (action, title, color) = match (&self.old, &self.new) {
            (None, Some(_)) => ("Tag de serveur ajouté", "tag_added", self.color()),
            (Some(_), None) => ("Tag de serveur retiré", "tag_removed", REMOVED),
            _ => ("Tag de serveur modifié", "tag_changed", self.color()),
        };
        let line = Line {
            guild_id: guild.to_string(),
            channel_id: None,
            user: format!("{} ({})", self.user_tag, self.user_id),
            action: action.to_string(),
            context: known_names::of_server(guild).await,
            module: "Membres",
            details: format!("{old} → {new}").replace("**", ""),
        };
        lines::add(db, line);

        let button = match self.user_id.parse() {
            Ok(user) => Some(case_button(user, lang).await),
            Err(_) => None,
        };
        let entry = Entry {
            guild,
            channel: None,
            kind: "member_tag_update",
            embed: Embed {
                title: format!("🏷️ {}", text(lang, title)),
                description: Some(format!("<@{0}> (`{0}`)", self.user_id)),
                color,
                fields: vec![
                    (text(lang, "old_tag"), old, true),
                    (text(lang, "new_tag"), new, true),
                ],
                thumbnail: self.badge_url,
                timestamp: iso_date(&now()),
                ..Embed::default()
            },
            by: Some(Who {
                id: self.user_id,
                tag: self.user_tag,
                reason: None,
            }),
            buttons: button.into_iter().collect(),
            files: Vec::new(),
        };
        journal::tell(db, lang, entry).await;
    }

    fn color(&self) -> u32 {
        if self.is_own_guild { OWN } else { OTHER }
    }
}

fn named(lang: Lang, shown: Option<&Shown>) -> String {
    match shown {
        Some(Shown { tag, server }) => format!("**{tag}** ({server})"),
        None => text(lang, "none_m"),
    }
}

fn text(lang: Lang, name: &str) -> String {
    said(lang, &format!("y5_advancedLogs_{name}"))
}
