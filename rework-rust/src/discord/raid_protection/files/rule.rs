//! The rule a channel follows: its own, else the one of its category, else the server's. A
//! thread may have one before those of its channel.
// Bot: fileExtensionFilter.ts, `resolveRule`.
use runique::prelude::*;

use base_database::data_server::data_server;
use base_discord::server_content::server::Channel;
use discord_automod::message_filters::posted::Posted;
use entities_protection::{
    file_filter_rule::{Entity, Model},
    raid_protection_config::Model as Settings,
};
use forms_file_filters::file_lists::GROUPS;

const EXECUTABLES: &str = "EXECUTABLES";
const WHITELIST: &str = "WHITELIST";

#[derive(PartialEq)]
pub(super) enum Mode {
    /// Only what the rule names is refused.
    Named,
    /// All but what the rule names is.
    AllBut,
}

pub(super) struct Rule {
    pub mode: Mode,
    groups: Vec<String>,
    extensions: Vec<String>,
    /// The text that names where it holds.
    pub scope: &'static str,
}

impl Rule {
    fn new(
        mode: &str,
        groups: Option<Vec<String>>,
        extensions: Option<Vec<String>>,
        scope: &'static str,
    ) -> Self {
        Self {
            mode: if mode == WHITELIST {
                Mode::AllBut
            } else {
                Mode::Named
            },
            groups: groups.unwrap_or_default(),
            extensions: extensions.unwrap_or_default(),
            scope,
        }
    }

    fn has_group(&self, name: &str) -> bool {
        self.groups.iter().any(|group| group == name)
    }

    pub(super) fn refuses(&self, extension: &str) -> bool {
        let mut groups = GROUPS.iter().filter(|(name, _)| self.has_group(name));
        let is_named = self.extensions.iter().any(|named| named == extension)
            || groups.any(|(_, extensions)| extensions.contains(&extension));
        is_named == (self.mode == Mode::Named)
    }

    /// Whether a file under a false name would get around the rule.
    pub(super) fn looks_for_disguises(&self) -> bool {
        self.mode == Mode::AllBut || self.has_group(EXECUTABLES)
    }
}

/// `None` when nothing says which files the channel takes.
pub(super) async fn of_channel(
    db: &ADb,
    posted: &Posted<'_>,
    settings: &Settings,
) -> Result<Option<Rule>, DbErr> {
    let data_id = data_server(db, posted.guild_id).await;
    let mut rules = search!(Entity => GuildId eq data_id).all(db).await?;
    if let Some((at, scope)) = closest(posted, &rules) {
        let Model {
            mode,
            groups,
            extensions,
            ..
        } = rules.swap_remove(at);
        return Ok(Some(Rule::new(&mode, groups, extensions, scope)));
    }
    let mode = settings.file_filter_mode.as_str();
    let is_on = matches!(mode, "BLACKLIST" | WHITELIST);
    Ok(is_on.then(|| {
        let (groups, extensions) = (&settings.file_groups, &settings.file_extensions);
        let scope = "x7_fileext_scope_server";
        Rule::new(mode, groups.clone(), extensions.clone(), scope)
    }))
}

/// Which of the rules is the closest to the channel of the message, and where it holds.
fn closest(posted: &Posted<'_>, rules: &[Model]) -> Option<(usize, &'static str)> {
    const CHANNEL: &str = "x7_fileext_scope_channel";
    const CATEGORY: &str = "x7_fileext_scope_category";

    let around = |id: &str| posted.server.channel(id)?.parent_id();
    let channel = posted.server.channel(posted.channel_id);
    let is_thread = channel.is_some_and(Channel::is_thread);
    let own = Some(posted.channel_id);
    let parent = around(posted.channel_id);
    let places = if is_thread {
        [
            (own, "x7_fileext_scope_thread"),
            (parent, CHANNEL),
            (parent.and_then(around), CATEGORY),
        ]
    } else {
        [(own, CHANNEL), (parent, CATEGORY), (None, CATEGORY)]
    };
    places.into_iter().find_map(|(id, scope)| {
        let id = id?;
        let at = rules.iter().position(|rule| rule.target_id == id)?;
        Some((at, scope))
    })
}
