//! Who sees a channel in the list of the server.
use runique::translation::Lang;

use super::rules::{ChannelRules, Said, change_to, said_of};
use crate::names::named;
use base_discord::{rights::permissions::VIEW_CHANNEL, server_content::channel_rules::RuleChange};
use base_writing::bot_texts::said;

named! {
    #[derive(Default)]
    Visibility {
        #[default]
        All = "tous",
        /// Hidden once locked, except from those let in.
        FollowsAccess = "acces",
        /// Hidden, even open, except from the owner, those let in and the roles let in.
        Private = "prive",
    }
}

impl Visibility {
    pub fn label(self, lang: Lang) -> String {
        said(lang, &format!("panel_tempvoice_visibility_{}", self.name()))
    }

    pub fn description(self, lang: Lang) -> String {
        said(
            lang,
            &format!("panel_tempvoice_visibility_{}_desc", self.name()),
        )
    }
}

/// A rule to change for the channel to be seen by the right people.
pub struct SeenChange {
    pub id: String,
    pub is_about_role: bool,
    pub change: RuleChange,
}

/// What to change for `visibility` to hold, in order; nothing when it does already.
/// Someone banned never sees the channel, even let in or with a role that is.
/// `roles_let_in` are those the channel has a rule about.
pub fn visibility_changes(
    rules: &ChannelRules,
    visibility: Visibility,
    owner_id: &str,
    roles_let_in: &[String],
    everyone_in_category: Said,
) -> Vec<SeenChange> {
    let everyone_sees = match visibility {
        Visibility::All => true,
        Visibility::FollowsAccess => !rules.is_locked(),
        Visibility::Private => false,
    };
    let banned = rules.banned();
    // Hidden is denied: left unsaid, it would hide nothing. Shown is what the category
    // says: Discord doesn't look at it again after the creation.
    let everyone = if everyone_sees {
        said_of(VIEW_CHANNEL, everyone_in_category)
    } else {
        Some(false)
    };
    let mut wanted = vec![(rules.guild_id.clone(), true, everyone)];
    if !everyone_sees {
        let members = std::iter::once(owner_id.to_string()).chain(rules.trusted(owner_id));
        let members = members.map(|id| (id, false));
        let roles = roles_let_in.iter().map(|id| (id.clone(), true));
        let seeing = members.chain(roles);
        let seeing = seeing.filter(|(id, _)| *id != rules.guild_id && !banned.contains(id));
        wanted.extend(seeing.map(|(id, is_about_role)| (id, is_about_role, Some(true))));
    }
    wanted.extend(banned.into_iter().map(|id| (id, false, Some(false))));
    wanted
        .into_iter()
        .filter(|(id, _, sees)| said_of(VIEW_CHANNEL, rules.of(id)) != *sees)
        .map(|(id, is_about_role, sees)| SeenChange {
            id,
            is_about_role,
            change: change_to(VIEW_CHANNEL, sees),
        })
        .collect()
}
