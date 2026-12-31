//! The commands the help knows, and the category of each.
//!
//! `commands.json` is what `apps/bot/src/commands.ts` declares to Discord, in English and
//! without the commands of the paused modules: to write again when a command changes.
use std::sync::LazyLock;

use runique::prelude::{Deserialize, serde_json};

use base_discord::rights::permissions;
use discord_shared::screens::panels::{DANGER, PRIMARY, SUCCESS, WARNING};

#[derive(Deserialize)]
pub struct Command {
    pub name: String,
    pub description: String,
    /// Those a member needs, as Discord writes them.
    permissions: Option<String>,
    #[serde(default)]
    pub options: Vec<Choice>,
}

/// An option, a subcommand or a group of subcommands.
#[derive(Deserialize)]
pub struct Choice {
    pub name: String,
    pub description: String,
    #[serde(rename = "type")]
    pub kind: u8,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub options: Vec<Choice>,
}

pub const SUBCOMMAND: u8 = 1;
pub const GROUP: u8 = 2;

pub static COMMANDS: LazyLock<Vec<Command>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("commands.json")).expect("the list of commands is valid")
});

pub fn named(name: &str) -> Option<&'static Command> {
    COMMANDS
        .iter()
        .find(|command| command.name.eq_ignore_ascii_case(name))
}

/// The command named so, else one whose name holds what was typed, else one named in it.
pub fn nearest(typed: &str) -> Option<&'static Command> {
    let mut commands = COMMANDS.iter();
    named(typed)
        .or_else(|| commands.find(|command| command.name.contains(typed)))
        .or_else(|| {
            COMMANDS
                .iter()
                .find(|command| typed.contains(&command.name))
        })
}

impl Command {
    pub fn category(&self) -> Category {
        match self.name.as_str() {
            "setup" | "config" | "ping" | "info" | "dashboard" | "serverstats" | "stats"
            | "activate" | "opt-out" | "privacy" => Category::GettingStarted,
            "suggest" | "suggestion-config" | "event" => Category::Feeds,
            "admin" | "sanction" | "dc" | "rescan" | "casier" | "absent" | "meeting" | "note"
            | "transcript" | "clear" | "channel" | "signal" | "demission" | "ticket" => {
                Category::Moderation
            }
            "profile" | "profil" | "leaderboard" | "invites" | "rank" => Category::Profile,
            name if name.starts_with("rpg-") => Category::Profile,
            _ => Category::Fun,
        }
    }

    /// The permissions it asks for; none when everyone has it.
    pub fn permissions(&self) -> Vec<&'static str> {
        let written = self.permissions.as_deref();
        let bits = written.and_then(|bits| bits.parse().ok());
        permissions::names(bits.unwrap_or(0))
    }

    /// Each way to write it.
    pub fn syntax(&self) -> Vec<String> {
        if !self.options.iter().any(Choice::is_path) {
            return vec![written(&self.name, &self.options)];
        }
        let mut ways = Vec::new();
        for choice in &self.options {
            let path = format!("{} {}", self.name, choice.name);
            match choice.kind {
                SUBCOMMAND => ways.push(written(&path, &choice.options)),
                GROUP => ways.extend(
                    choice
                        .options
                        .iter()
                        .map(|inner| written(&format!("{path} {}", inner.name), &inner.options)),
                ),
                _ => {}
            }
        }
        ways
    }
}

impl Choice {
    fn is_path(&self) -> bool {
        matches!(self.kind, SUBCOMMAND | GROUP)
    }
}

fn written(path: &str, options: &[Choice]) -> String {
    let options = options.iter().map(|option| match option.required {
        true => format!(" <{}>", option.name),
        false => format!(" [{}]", option.name),
    });
    format!("`/{path}{}`", String::from_iter(options))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Category {
    GettingStarted,
    Feeds,
    Moderation,
    Profile,
    Fun,
}

impl Category {
    pub const ALL: [Self; 5] = [
        Self::GettingStarted,
        Self::Feeds,
        Self::Moderation,
        Self::Profile,
        Self::Fun,
    ];

    /// The one under this key; the first when it isn't known.
    pub fn named(key: &str) -> Self {
        let mut all = Self::ALL.into_iter();
        all.find(|category| category.key() == key)
            .unwrap_or(Self::GettingStarted)
    }

    /// As its texts and the buttons name it.
    pub fn key(self) -> &'static str {
        match self {
            Self::GettingStarted => "getting_started",
            Self::Feeds => "feeds",
            Self::Moderation => "mod",
            Self::Profile => "profile",
            Self::Fun => "fun",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Self::GettingStarted => ":settings:",
            Self::Feeds => ":news:",
            Self::Moderation => ":shield:",
            Self::Profile => ":profile:",
            Self::Fun => ":star:",
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Self::GettingStarted | Self::Fun => PRIMARY,
            Self::Feeds => WARNING,
            Self::Moderation => DANGER,
            Self::Profile => SUCCESS,
        }
    }

    /// Its commands, by name.
    pub fn commands(self) -> Vec<&'static Command> {
        let commands = COMMANDS.iter();
        let mut commands = Vec::from_iter(commands.filter(|command| command.category() == self));
        commands.sort_by(|one, other| one.name.cmp(&other.name));
        commands
    }
}
