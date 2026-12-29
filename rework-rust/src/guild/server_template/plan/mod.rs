//! The channels, the roles and the modules a server can be laid out with, and which of
//! them go together. The page previews this same plan.
mod building;
mod items;
mod modules;

use runique::{prelude::*, translation::Lang};

use base_discord::rights::permissions::{MANAGE_CHANNELS, MANAGE_ROLES};
use items::CHANNELS;
use modules::MODULES;

/// All of it, in the order it is shown and made.
pub static PLAN: LazyLock<Vec<Item>> =
    LazyLock::new(|| CHANNELS.iter().chain(&MODULES).copied().collect());

#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Role,
    Category,
    Text,
    Voice,
    Module,
}

/// Whom a channel is open to.
#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Audience {
    Staff,
    /// Those who have the member role: once verified, when there is a captcha.
    Member,
    /// Those who haven't gone through the captcha yet.
    Pending,
    Everyone,
}

#[derive(Clone, Copy)]
pub enum Name {
    /// A text of the bot, by its key.
    OfBot(&'static str),
    /// The same in every language.
    Own(&'static str),
}

#[derive(Clone, Copy)]
pub struct Item {
    pub key: &'static str,
    pub section: &'static str,
    pub kind: Kind,
    /// The category it goes in.
    pub parent: Option<&'static str>,
    name: Name,
    /// What it serves in Kotbo.
    pub wiring: Option<&'static str>,
    pub audience: Audience,
    /// The bot alone writes there.
    pub read_only: bool,
    /// It goes with its section.
    pub required: bool,
    pub module_id: Option<&'static str>,
    /// The channel that turns this module on.
    pub linked_to: Option<&'static str>,
    /// What it doesn't work without, in another section.
    pub depends_on: Option<&'static str>,
}

impl Item {
    /// Its name on Discord, in the language of the server.
    pub fn name(&self, lang: Lang) -> String {
        match self.name {
            Name::OfBot(key) => lang.get(&format!("bot.{key}")).into_owned(),
            Name::Own(name) => name.to_string(),
        }
    }

    pub fn shown(&self, lang: Lang) -> ShownItem {
        ShownItem {
            key: self.key,
            section: self.section,
            kind: self.kind,
            parent: self.parent,
            name: self.name(lang),
            wiring: self.wiring,
            audience: self.audience,
            read_only: self.read_only,
            required: self.required,
            module_id: self.module_id,
            linked_to: self.linked_to,
            depends_on: self.depends_on,
        }
    }
}

/// An item as the page reads it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownItem {
    pub key: &'static str,
    pub section: &'static str,
    pub kind: Kind,
    pub parent: Option<&'static str>,
    pub name: String,
    pub wiring: Option<&'static str>,
    pub audience: Audience,
    pub read_only: bool,
    pub required: bool,
    pub module_id: Option<&'static str>,
    pub linked_to: Option<&'static str>,
    pub depends_on: Option<&'static str>,
}

pub fn find(key: &str) -> Option<&'static Item> {
    PLAN.iter().find(|item| item.key == key)
}

/// All but the captcha: it closes the server to whoever hasn't answered, which is for
/// the staff to choose.
pub fn usual_selection() -> Vec<&'static str> {
    keys_of(|item| item.section != "captcha")
}

/// For a server already lived in: only what makes nothing on Discord.
pub fn takeover_selection() -> Vec<&'static str> {
    keys_of(|item| item.kind == Kind::Module)
}

fn keys_of(keeps: impl Fn(&Item) -> bool) -> Vec<&'static str> {
    PLAN.iter()
        .filter(|item| keeps(item))
        .map(|item| item.key)
        .collect()
}

/// What was picked, with all it needs: the category of a channel, what a section or
/// another item can't do without. In the order of the plan.
pub fn completed<'a>(picked: impl IntoIterator<Item = &'a str>) -> Vec<&'static str> {
    let mut kept: HashSet<&'static str> = picked
        .into_iter()
        .filter_map(find)
        .flat_map(|item| [Some(item.key), item.parent])
        .flatten()
        .collect();
    let sections: HashSet<&str> = PLAN
        .iter()
        .filter(|item| kept.contains(item.key))
        .map(|item| item.section)
        .collect();
    let required = |item: &&Item| item.required && sections.contains(item.section);
    kept.extend(PLAN.iter().filter(required).map(|item| item.key));
    let needed: Vec<&'static str> = PLAN
        .iter()
        .filter(|item| kept.contains(item.key))
        .filter_map(|item| item.depends_on)
        .collect();
    kept.extend(needed);
    // An empty category wouldn't even show in the list of channels.
    for category in PLAN.iter().filter(|item| item.kind == Kind::Category) {
        let holds = |item: &Item| item.parent == Some(category.key) && kept.contains(item.key);
        if !PLAN.iter().any(holds) {
            kept.remove(category.key);
        }
    }
    keys_of(|item| kept.contains(item.key))
}

/// The permissions the bot needs, with the key of the name of each.
pub fn needed_permissions(selection: &[&str]) -> Vec<(u128, &'static str)> {
    let makes_role = |key: &&str| find(key).is_some_and(|item| item.kind == Kind::Role);
    let mut needed = vec![(MANAGE_CHANNELS, "bot.y1_audit_perm_manage_channels")];
    if selection.iter().any(makes_role) {
        needed.push((MANAGE_ROLES, "bot.y1_audit_perm_manage_roles"));
    }
    needed
}
