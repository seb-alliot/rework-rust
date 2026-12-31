//! What a rule finds in the messages, judged as the filters of the bot do: a rule tried
//! otherwise than it runs would reassure for nothing.
// Bot: ruleSimulation.ts, `compileRule`, `findSpamBursts`, `falsePositiveHint`;
// capsDetection.ts.
use std::collections::{BTreeMap, VecDeque};

use runique::chrono::TimeDelta;
use runique::{prelude::*, regex::escape, translation::Lang};

use super::{history::Past, rule::Rule};
use guild_moderation::bot_texts::filled;

/// The most passages marked in a message, and mentions.
const MOST_MARKED: usize = 10;
const MOST_MENTIONS: usize = 20;
/// The most words named.
const MOST_NAMED: usize = 3;

pub static INVITATION: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)discord\.(?:gg|io|me|li)/.|discord\.com/invite/."));
static INVITATION_LINK: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)(?:discord\.(?:gg|io|me|li)|discord\.com/invite)/\S+"));
pub static EVERYONE: LazyLock<Regex> = LazyLock::new(|| pattern("(?i)@(?:everyone|here)"));
static MENTION: LazyLock<Regex> = LazyLock::new(|| pattern("<@!?[0-9]+>"));
static CUSTOM_EMOJI: LazyLock<Regex> = LazyLock::new(|| pattern("<a?:[A-Za-z0-9_]+:[0-9]+>"));
static UNICODE_EMOJI: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"[\x{1F300}-\x{1F9FF}\x{2700}-\x{27BF}\x{2600}-\x{26FF}\x{1F1E6}-\x{1F1FF}]")
});

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("the patterns of the filters are valid")
}

/// What a rule found in a message.
pub struct Match {
    why: Why,
    /// The passages found, in bytes.
    pub marked: Vec<(usize, usize)>,
}

enum Why {
    Invitation,
    Capitals(i64),
    Emojis(usize),
    Mentions(usize),
    Everyone,
    Words(Vec<String>),
    Expression,
    Burst { count: usize, seconds: i64 },
}

/// The messages a rule found, by their place in the history.
pub type Found = BTreeMap<usize, Match>;

impl Match {
    fn new(why: Why, marked: Vec<(usize, usize)>) -> Self {
        Self { why, marked }
    }

    /// Why the message was found, as the bot would write it.
    pub fn said(&self, lang: Lang) -> String {
        let text = |key: &str, values: &[(&str, &str)]| {
            filled(&lang.get(&format!("api.sim_found_{key}")), values)
        };
        let counted =
            |key: &str, count: &dyn std::fmt::Display| text(key, &[("count", &count.to_string())]);
        match &self.why {
            Why::Invitation => text("invitation", &[]),
            Why::Capitals(percent) => counted("capitals", percent),
            Why::Emojis(count) => counted("emojis", count),
            Why::Mentions(count) => counted("mentions", count),
            Why::Everyone => text("everyone", &[]),
            Why::Words(words) => text("words", &[("words", &words.join(", "))]),
            Why::Expression => text("expression", &[]),
            Why::Burst { count, seconds } => {
                let (count, seconds) = (count.to_string(), seconds.to_string());
                text("burst", &[("count", &count), ("seconds", &seconds)])
            }
        }
    }
}

/// Plays `rule` on `messages`, from the oldest.
pub fn play(rule: &Rule, messages: &[Past]) -> Found {
    match rule {
        Rule::Spam {
            limit,
            interval_seconds,
        } => bursts(messages, *limit, *interval_seconds),
        Rule::Links { whitelist } => each(messages, |message| {
            let content = message.content.as_str();
            let is_allowed = || whitelist.iter().any(|domain| content.contains(domain));
            (INVITATION.is_match(content) && !is_allowed()).then(|| {
                Match::new(
                    Why::Invitation,
                    marks(&INVITATION_LINK, content, MOST_MARKED),
                )
            })
        }),
        Rule::Caps {
            threshold_percent,
            min_length,
        } => each(messages, |message| {
            let percent = capitals(&message.content, *min_length)?;
            (percent >= f64::from(*threshold_percent))
                .then(|| Match::new(Why::Capitals(percent.round() as i64), Vec::new()))
        }),
        Rule::Emojis { limit } => each(messages, |message| {
            let count = emojis(&message.content);
            (count > *limit).then(|| Match::new(Why::Emojis(count), Vec::new()))
        }),
        Rule::Mentions { limit } => each(messages, |message| {
            let count = message.mention_count;
            (count > *limit).then(|| {
                let marked = marks(&MENTION, &message.content, MOST_MENTIONS);
                Match::new(Why::Mentions(count), marked)
            })
        }),
        Rule::Everyone => each(messages, |message| {
            let marked = marks(&EVERYONE, &message.content, MOST_MARKED);
            (!marked.is_empty()).then(|| Match::new(Why::Everyone, marked))
        }),
        Rule::Expression(expression) => each(messages, |message| {
            let marked = marks(expression, &message.content, MOST_MARKED);
            (!marked.is_empty()).then(|| Match::new(Why::Expression, marked))
        }),
        Rule::Keywords { keywords, allowed } => {
            let words = Words::of(keywords, allowed);
            each(messages, |message| words.found_in(&message.content))
        }
    }
}

/// Judges the messages one by one, but those without a text.
fn each(messages: &[Past], judge: impl Fn(&Past) -> Option<Match>) -> Found {
    let written = messages.iter().enumerate();
    let written = written.filter(|(_, message)| !message.content.is_empty());
    written
        .filter_map(|(at, message)| Some((at, judge(message)?)))
        .collect()
}

/// The passages of `content` the expression finds, `most` at the most; none for a match of
/// nothing.
fn marks(expression: &Regex, content: &str, most: usize) -> Vec<(usize, usize)> {
    let found = expression
        .find_iter(content)
        .filter(|found| !found.is_empty());
    let found = found.map(|found| (found.start(), found.end()));
    found.take(most).collect()
}

/// How many emojis `content` has, those of the servers included.
pub fn emojis(content: &str) -> usize {
    CUSTOM_EMOJI.find_iter(content).count() + UNICODE_EMOJI.find_iter(content).count()
}

/// The share of capitals among the letters of `content`, in percent; `None` with fewer
/// than `least` letters. The name of an emoji isn't written by hand.
pub fn capitals(content: &str, least: usize) -> Option<f64> {
    let written = CUSTOM_EMOJI.replace_all(content, "");
    let letters = written.bytes().filter(u8::is_ascii_alphabetic);
    let (count, capitals) = letters.fold((0, 0), |(count, capitals), letter| {
        (
            count + 1,
            capitals + usize::from(letter.is_ascii_uppercase()),
        )
    });
    (count >= least.max(1)).then_some(capitals as f64 / count as f64 * 100.0)
}

/// The words of the filter, with the meaning Discord's own gives them: `chat` is the whole
/// word, `chat*` starts one, `*chat` ends one, `*chat*` is anywhere.
struct Words<'a> {
    refused: Vec<(&'a str, Regex)>,
    allowed: Vec<Regex>,
}

impl<'a> Words<'a> {
    fn of(refused: &'a [String], allowed: &[String]) -> Self {
        let refused = refused.iter();
        Self {
            refused: refused
                .filter_map(|word| Some((word.as_str(), as_expression(word)?)))
                .collect(),
            allowed: allowed
                .iter()
                .filter_map(|word| as_expression(word))
                .collect(),
        }
    }

    fn found_in(&self, content: &str) -> Option<Match> {
        let (mut marked, mut words) = (Vec::new(), Vec::new());
        for (word, expression) in &self.refused {
            let found = marks(expression, content, MOST_MARKED).into_iter();
            let before = marked.len();
            marked.extend(found.filter(|(start, end)| {
                let hit = &content[*start..*end];
                !self.allowed.iter().any(|allowed| allowed.is_match(hit))
            }));
            if marked.len() > before && words.len() < MOST_NAMED {
                words.push((*word).to_string());
            }
        }
        marked.sort_by_key(|(start, _)| *start);
        (!marked.is_empty()).then(|| Match::new(Why::Words(words), marked))
    }
}

fn as_expression(keyword: &str) -> Option<Regex> {
    let core = keyword.trim_matches('*');
    if core.is_empty() {
        return None;
    }
    let start = if keyword.starts_with('*') {
        r"\w*"
    } else {
        r"\b{start-half}"
    };
    let end = if keyword.ends_with('*') {
        r"\w*"
    } else {
        r"\b{end-half}"
    };
    let written = format!("(?i){start}{}{end}", escape(core));
    Regex::new(&written)
        .inspect_err(|error| tracing::warn!(%error, "mot du filtre inexploitable"))
        .ok()
}

/// The messages past `limit` from one author within the last `seconds`.
fn bursts(messages: &[Past], limit: usize, seconds: i64) -> Found {
    let window = TimeDelta::seconds(seconds);
    let mut recent: HashMap<&str, VecDeque<NaiveDateTime>> = HashMap::new();
    let mut found = Found::new();
    for (at, message) in messages.iter().enumerate() {
        let recent = recent.entry(message.author_id.as_str()).or_default();
        let since = message.created_at - window;
        while recent.front().is_some_and(|sent| *sent <= since) {
            recent.pop_front();
        }
        recent.push_back(message.created_at);
        let count = recent.len();
        if count > limit {
            found.insert(at, Match::new(Why::Burst { count, seconds }, Vec::new()));
        }
    }
    found
}

/// Why the rule may be wrong about the message: never a verdict, only what to look at
/// first.
pub fn hint(message: &Past, found: &Match, is_by_staff: bool, lang: Lang) -> Option<String> {
    let content = message.content.as_str();
    let mut starts = found.marked.iter().map(|(start, _)| *start);
    let is_in_code = |start: usize| {
        let before = &content[..start];
        before.matches("```").count() % 2 == 1 || before.matches('`').count() % 2 == 1
    };
    let is_quoted = |start: usize| {
        let line = content[..start].rfind('\n').map_or(0, |at| at + 1);
        content[line..].starts_with("> ")
    };
    let hint = if is_by_staff {
        "staff"
    } else if starts.clone().any(is_in_code) {
        "code"
    } else if starts.any(is_quoted) {
        "quote"
    } else {
        return None;
    };
    Some(lang.get(&format!("api.sim_hint_{hint}")).to_string())
}
