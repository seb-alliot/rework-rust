//! The rules of a channel, read, and the changes made to them.
use base_discord::{
    requests::changes::Target,
    rights::permissions::{CONNECT, VIEW_CHANNEL, parse},
    server_content::channel_rules::{NewRule, RuleChange},
};

/// What a channel or its category says of someone: what it allows, then what it denies,
/// as `rule_of` gives it. Nothing said is `(0, 0)`.
pub type Said = (u128, u128);

#[derive(Clone)]
pub struct Rule {
    /// Of the role or the member it is about; `@everyone` has the server's.
    pub id: String,
    pub is_about_role: bool,
    pub allow: u128,
    pub deny: u128,
}

impl Rule {
    pub(super) fn target(&self) -> Target<'_> {
        if self.is_about_role {
            Target::Role(&self.id)
        } else {
            Target::Member(&self.id)
        }
    }
}

impl From<&NewRule> for Rule {
    fn from(rule: &NewRule) -> Self {
        let (allow, deny) = rule.permissions();
        Self {
            id: rule.target_id().to_string(),
            is_about_role: rule.is_about_role(),
            allow: parse(allow),
            deny: parse(deny),
        }
    }
}

/// The rules of a temporary channel as they are now.
pub struct ChannelRules {
    pub guild_id: String,
    pub bot_id: String,
    pub rules: Vec<Rule>,
}

impl ChannelRules {
    pub fn of(&self, id: &str) -> Said {
        let rule = self.rules.iter().find(|rule| rule.id == id);
        rule.map_or((0, 0), |rule| (rule.allow, rule.deny))
    }

    /// What it says of everyone.
    pub fn of_everyone(&self) -> Said {
        self.of(&self.guild_id)
    }

    pub fn is_locked(&self) -> bool {
        self.of_everyone().1 & CONNECT != 0
    }

    /// Those about a member by name, the bot and `owner_id` left out: theirs come from
    /// what they are, not from a choice.
    pub(crate) fn about_guests<'a>(&'a self, owner_id: &'a str) -> impl Iterator<Item = &'a Rule> {
        self.rules.iter().filter(move |rule| {
            !rule.is_about_role && rule.id != owner_id && rule.id != self.bot_id
        })
    }

    /// The members let in by name.
    pub fn trusted(&self, owner_id: &str) -> Vec<String> {
        self.about_guests(owner_id)
            .filter(|rule| rule.deny & VIEW_CHANNEL == 0 && rule.allow & CONNECT != 0)
            .map(|rule| rule.id.clone())
            .collect()
    }

    /// The members banned from it. An owner may be: the staff can.
    pub fn banned(&self) -> Vec<String> {
        self.about_guests("")
            .filter(|rule| rule.deny & VIEW_CHANNEL != 0)
            .map(|rule| rule.id.clone())
            .collect()
    }
}

/// What a rule says of one permission; `None` for nothing.
pub fn said_of(permission: u128, (allowed, denied): Said) -> Option<bool> {
    if denied & permission != 0 {
        Some(false)
    } else if allowed & permission != 0 {
        Some(true)
    } else {
        None
    }
}

/// The change that makes a rule say so; `None` leaves it to the other rules.
pub fn change_to(permissions: u128, said: Option<bool>) -> RuleChange {
    let mut change = RuleChange::default();
    match said {
        Some(true) => change.allow = permissions,
        Some(false) => change.deny = permissions,
        None => change.unset = permissions,
    }
    change
}

/// Gives `permissions` back to the category. A channel copied the rules of its category at
/// its birth and doesn't follow them since: leaving them unsaid would give them back to
/// the server.
pub fn from_category(permissions: u128, (allowed, denied): Said) -> RuleChange {
    RuleChange {
        allow: permissions & allowed & !denied,
        deny: permissions & denied,
        unset: permissions & !(allowed | denied),
    }
}

/// `change` without a word on `permissions`.
pub(crate) fn silent_on(permissions: u128, change: RuleChange) -> RuleChange {
    RuleChange {
        allow: change.allow & !permissions,
        deny: change.deny & !permissions,
        unset: change.unset & !permissions,
    }
}

/// Both changes in one, `last` having the last word.
pub(crate) fn followed_by(first: RuleChange, last: RuleChange) -> RuleChange {
    let first = silent_on(last.allow | last.deny | last.unset, first);
    RuleChange {
        allow: first.allow | last.allow,
        deny: first.deny | last.deny,
        unset: first.unset | last.unset,
    }
}

pub(crate) fn speaks_of(permission: u128, change: RuleChange) -> bool {
    (change.allow | change.deny | change.unset) & permission != 0
}
