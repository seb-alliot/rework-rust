//! What the page shows of the nicknames.
use runique::prelude::*;

use super::word_lists::{Allowed, Language, WordList, Words};
use pages_core::dashboard::shared::{
    forms::form_choices,
    page::member_visit::Visit,
    people::shown_members::{MemberFiles, ShownMember},
    writing::translated_texts::text,
};

/// The most the bot names at once.
const NAMED_AT_ONCE: usize = 100;

/// `/nickname-moderation`
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Config {
    pub(super) enabled: bool,
    whitelist: Vec<String>,
    pub(super) bypass: Vec<String>,
    on_join: bool,
    on_update: bool,
    check_invisible: bool,
    pub(super) check_global: bool,
    pub(super) check_custom: bool,
    discord_auto_mod_sync: bool,
}

#[derive(Serialize)]
pub(super) struct Content {
    /// The module is on, but the bot checks nothing.
    pub(super) is_paused: bool,
    /// What replaces a nickname, in the bot's language.
    pub(super) replaced_by: &'static str,
    pub(super) moments: Checks,
    pub(super) refusals: Checks,
    pub(super) discord_rule: Switch,
    pub(super) words: WordList,
    pub(super) allowed: Vec<Allowed>,
    pub(super) exempt: Vec<ShownMember>,
}

/// Switches of which one at least has to be on.
#[derive(Serialize)]
pub(super) struct Checks {
    title: String,
    switches: Vec<Switch>,
    warning: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Switch {
    /// As the bot names it.
    name: &'static str,
    label: String,
    is_on: bool,
}

/// The members the bot leaves alone; those it can't name keep their id.
pub(super) async fn exempt(
    visit: &Visit,
    ids: &[String],
    files: &MemberFiles<'_>,
) -> Vec<ShownMember> {
    let mut shown = Vec::with_capacity(ids.len());
    for ids in ids.chunks(NAMED_AT_ONCE) {
        let asked: Vec<&str> = ids.iter().map(String::as_str).collect();
        let known = form_choices::members(visit, &asked).await;
        shown.extend(ids.iter().map(|id| {
            let member = known.get(id);
            files.show(
                id,
                member.map(|member| member.display_name.as_str()),
                member.and_then(|member| member.avatar_url.as_deref()),
            )
        }));
    }
    shown
}

impl Content {
    pub(super) fn of(
        config: Config,
        words: Words,
        language: Option<Language>,
        guild_id: &str,
        is_own: bool,
    ) -> Self {
        let speaks_french = language.map_or_else(
            || runique::translation::current_lang().code() == "fr",
            |language| language.locale == "fr",
        );
        Self {
            is_paused: !config.enabled,
            replaced_by: if speaks_french {
                "pseudo non conforme | automod"
            } else {
                "non-compliant nickname | automod"
            },
            moments: Checks::of(
                "nm_group_when",
                [
                    ("onJoin", "nm_watch_join", config.on_join),
                    ("onUpdate", "nm_watch_update", config.on_update),
                ],
                config.enabled.then_some("nm_warn_never"),
            ),
            refusals: Checks::of(
                "nm_group_what",
                [
                    (
                        "checkInvisible",
                        "nm_watch_invisible",
                        config.check_invisible,
                    ),
                    ("checkGlobal", "nm_watch_global", config.check_global),
                    ("checkCustom", "nm_watch_custom", config.check_custom),
                ],
                config.enabled.then_some("nm_warn_nothing"),
            ),
            discord_rule: Switch::of((
                "discordAutoModSync",
                "nm_discord_automod",
                config.discord_auto_mod_sync,
            )),
            words: WordList::of(words, &config, guild_id, is_own),
            allowed: config.whitelist.into_iter().map(Allowed::of).collect(),
            exempt: Vec::new(),
        }
    }
}

impl Checks {
    /// `warning`: what to say when every one is off.
    pub(super) fn of<const COUNT: usize>(
        title: &str,
        switches: [(&'static str, &str, bool); COUNT],
        warning: Option<&str>,
    ) -> Self {
        let switches: Vec<Switch> = switches.into_iter().map(Switch::of).collect();
        Self {
            title: text(title),
            warning: warning
                .filter(|_| switches.iter().all(|switch| !switch.is_on))
                .map(text),
            switches,
        }
    }
}

impl Switch {
    pub(super) fn of((name, label, is_on): (&'static str, &str, bool)) -> Self {
        Self {
            name,
            label: text(label),
            is_on,
        }
    }
}
