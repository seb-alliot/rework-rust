//! Giving a member the nickname of the refused names, and saying so in the journals.
// Bot: `checkAndRename` of nicknameModeration.ts and `scanAndModeratePseudos`.
use runique::{prelude::*, translation::Lang};

use base_database::db::now;
use base_discord::{
    DiscordError,
    members::nickname_and_voice::rename,
    requests::messages::{Embed, Message},
    server_content::server::{Member, Server},
};
use base_discord_people::identities::any_avatar_of;
use base_writing::format::iso_date;
use guild_core::journal::{self, Entry};
use guild_discord_logs::event_channel;
use guild_moderation::bot_texts::said;

use crate::rules::replacement;

const ORANGE: u32 = 0xf4_a261;
const PICTURE: u16 = 128;

/// What made the name be looked at, as the journals say it.
pub struct Occasion {
    title: &'static str,
    footer: &'static str,
    who: &'static str,
    action: &'static str,
    kind: &'static str,
}

/// The member arrived, or changed their name.
pub const AT_ONCE: Occasion = Occasion {
    title: "nickmod_log_title_auto",
    footer: "nickmod_log_footer_auto",
    who: "Automod",
    action: "Renommage automatique de pseudo",
    kind: "Automatique",
};

/// Somebody had all the names looked at.
pub const SCAN: Occasion = Occasion {
    title: "nickmod_log_title_rescan",
    footer: "nickmod_log_footer_rescan",
    who: "Automod (Rescan)",
    action: "Renommage automatique de pseudo (rescan)",
    kind: "Manuel",
};

pub struct Place<'a> {
    pub db: &'a ADb,
    pub guild_id: &'a str,
    pub server: &'a Server,
    /// The channel of the journals.
    pub log_channel_id: Option<&'a str>,
    pub lang: Lang,
}

impl Place<'_> {
    pub async fn replace(&self, member: &Member, occasion: &Occasion) -> Result<(), DiscordError> {
        let (guild_id, lang) = (self.guild_id, self.lang);
        let (user_id, original) = (member.id(), member.shown_name());
        let given = replacement(lang);
        let why = said(lang, "nickmod_rename_reason", &[("original", original)]);
        rename(guild_id, user_id, Some(&given), &why).await?;
        tracing::info!(guild_id, user_id, original, "pseudo non conforme remplacé");

        let tag = member.user.tag();
        let text = |key: &str| said(lang, key, &[]);
        let embed = Embed {
            color: ORANGE,
            title: text(occasion.title),
            fields: vec![
                (
                    text("nickmod_log_member"),
                    format!("<@{user_id}> `{tag}`"),
                    false,
                ),
                (text("nickmod_log_original"), format!("`{original}`"), true),
                (text("nickmod_log_applied"), format!("`{given}`"), true),
            ],
            thumbnail: Some(any_avatar_of(guild_id, member, PICTURE)),
            footer: Some(text(occasion.footer)),
            timestamp: iso_date(&now()),
            ..Embed::default()
        };
        let message = Message::embed(embed);
        event_channel::publish(self.db, guild_id, "automod_nickname", None, message).await;

        let details = format!("Pseudo \"{original}\" remplacé par \"{given}\" pour {tag}");
        let entry = Entry {
            module: "Modération des pseudos",
            action: occasion.action,
            details: &details,
            kind: occasion.kind,
            channel_id: self.log_channel_id,
        };
        let (who, context) = (occasion.who.to_string(), self.server.name.clone());
        if let Err(error) = journal::write(self.db, guild_id, who, entry, context).await {
            tracing::warn!(%error, guild_id, "pseudo remplacé non journalisé");
        }
        Ok(())
    }
}
