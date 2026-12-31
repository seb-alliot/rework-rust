//! Which names the server refuses.
// Bot: nicknameModerationService.ts, `isNicknameProblematic`.
use runique::{prelude::*, sea_orm::DerivePartialModel, translation::Lang};

use base_database::server_part::ServerPart;
use base_discord::server_content::server::Member;
use entities_servers::guild;
use guild_automod::banned_text::{BannedWords, Lists};
use guild_core::language::AVAILABLE;
use guild_moderation::bot_texts::said;

/// The longest nickname Discord takes.
const LONGEST: usize = 32;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
pub struct Settings {
    pub auto_nickname_moderation_enabled: bool,
    pub nick_mod_on_join: bool,
    pub nick_mod_on_update: bool,
    /// The channel of the journals, which the entries of the dashboard name.
    pub log_channel_id: Option<String>,
    nickname_moderation_whitelist: Option<Vec<String>>,
    nickname_moderation_bypass: Option<Vec<String>>,
    nick_mod_check_invisible: bool,
    nick_mod_check_global: bool,
    nick_mod_check_custom: bool,
}

pub struct Rules {
    pub settings: Settings,
    words: BannedWords,
}

impl Rules {
    pub async fn with(db: &ADb, guild_id: &str, settings: Settings) -> Result<Self, DbErr> {
        let lists = Lists {
            of_all: settings.nick_mod_check_global,
            its_own: settings.nick_mod_check_custom,
        };
        let words = BannedWords::of(db, guild_id, lists).await?;
        Ok(Self { settings, words })
    }

    /// Of a server the database knows.
    pub async fn of(db: &ADb, guild_id: &str) -> Result<Option<Self>, DbErr> {
        match Settings::of_server(db, guild_id).await? {
            Some(settings) => Ok(Some(Self::with(db, guild_id, settings).await?)),
            None => Ok(None),
        }
    }

    pub fn refuse(&self, member: &Member) -> bool {
        let name = member.shown_name();
        if name.trim().is_empty() {
            return true;
        }
        if self.settings.nick_mod_check_invisible && name.chars().all(is_invisible) {
            return true;
        }
        let listed = |list: &Option<Vec<String>>, is_it: &dyn Fn(&str) -> bool| {
            list.iter().flatten().any(|kept| is_it(kept))
        };
        let folded = name.trim().to_lowercase();
        let is_exempt = is_replacement(name)
            || listed(&self.settings.nickname_moderation_bypass, &|id| {
                id == member.id()
            })
            || listed(&self.settings.nickname_moderation_whitelist, &|kept| {
                kept.trim().to_lowercase() == folded
            });
        !is_exempt && self.words.are_in(name)
    }
}

fn is_invisible(character: char) -> bool {
    character.is_whitespace()
        || matches!(
            character,
            '\u{200B}'..='\u{200D}' | '\u{AD}' | '\u{FEFF}' | '\u{2060}' | '\u{180E}'
        )
}

/// The nickname given instead, in the language of the server.
pub fn replacement(lang: Lang) -> String {
    let nickname = said(lang, "nickmod_safe_nickname", &[]);
    nickname.trim().chars().take(LONGEST).collect()
}

/// Whether the name was already given by the moderation, in any language: a server that
/// changes its own must not see them all replaced again.
pub fn is_replacement(name: &str) -> bool {
    let name = name.trim().to_lowercase();
    AVAILABLE
        .iter()
        .any(|lang| replacement(Lang::from(*lang)).to_lowercase() == name)
}
