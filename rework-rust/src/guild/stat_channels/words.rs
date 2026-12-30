//! The words between braces that stand for what has to be looked for, so that only what a
//! name holds is. The others (`{server}`, `{members}`…) are those of every message of the
//! bot: `guild_core::placeholders`.
use crate::settings::StatChannels;

/// A number of the server.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Figure {
    /// Bots included.
    Members,
    Humans,
    Bots,
    /// Bots included, whatever their status.
    Online,
    Voice,
    /// Threads still open and categories included.
    Channels,
    Categories,
    Boosts,
    /// The members seen during the last day.
    Activity,
    OfRole(String),
    /// Always 0: a role that wasn't chosen.
    Nothing,
}

/// What the statistics say of the last seven days, or of the invitations.
#[derive(Clone, Copy)]
pub enum Fact {
    Messages,
    /// The members who came invited and are still there.
    Invited,
    TopChatter,
    TopInviter,
    TopEmoji,
}

type Words = &'static [&'static str];

static FIGURES: [(Words, Figure); 6] = [
    (&["{server.human_count}"], Figure::Humans),
    (&["{botCount}", "{bots}"], Figure::Bots),
    (&["{onlineCount}", "{online}", "{enLigne}"], Figure::Online),
    (&["{voiceCount}", "{vocal}"], Figure::Voice),
    (&["{categoryCount}", "{categories}"], Figure::Categories),
    (&["{activityCount}", "{actifs}"], Figure::Activity),
];

const OF_ROLE: Words = &["{roleCount}"];

static FACTS: [(Words, Fact); 5] = [
    (&["{messages7j}", "{messages7d}"], Fact::Messages),
    (&["{invites}"], Fact::Invited),
    (&["{topchatter}"], Fact::TopChatter),
    (&["{topinviter}"], Fact::TopInviter),
    (&["{topemoji}"], Fact::TopEmoji),
];

fn is_in(text: &str, words: Words) -> bool {
    words.iter().any(|word| text.contains(word))
}

impl StatChannels {
    /// The figures `text` holds, each with the words that stand for it.
    pub fn figures_in(&self, text: &str) -> Vec<(Words, &Figure)> {
        let figures = FIGURES.iter().map(|(words, figure)| (*words, figure));
        let figures = figures.chain([(OF_ROLE, &self.role)]);
        figures.filter(|(words, _)| is_in(text, words)).collect()
    }
}

pub fn facts_in(text: &str) -> Vec<(Words, Fact)> {
    let facts = FACTS.iter().copied();
    facts.filter(|(words, _)| is_in(text, words)).collect()
}

/// `text` with `value` instead of each of the `words`.
pub fn put(text: String, words: &[&str], value: &str) -> String {
    words.iter().fold(text, |text, word| {
        if text.contains(word) {
            text.replace(word, value)
        } else {
            text
        }
    })
}
