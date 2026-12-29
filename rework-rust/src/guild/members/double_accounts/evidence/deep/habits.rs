//! How an account writes: its usual words, its rhythm, its hours, who it talks to.
// Bot: dc/behavioralProfile.ts.
use runique::chrono::{Datelike, Timelike};
use runique::{prelude::*, utils::aliases::ADb};

use base_writing::{format::without_accents, sent_values::length};
use entities_measures::message_log::{Column, Entity};

/// The small words and the turns of phrase one uses without thinking of it.
const USUAL_WORDS: [&str; 49] = [
    "le",
    "la",
    "les",
    "de",
    "des",
    "un",
    "une",
    "et",
    "ou",
    "mais",
    "donc",
    "car",
    "je",
    "tu",
    "il",
    "elle",
    "on",
    "nous",
    "vous",
    "ils",
    "ca",
    "pas",
    "plus",
    "trop",
    "vraiment",
    "franchement",
    "wsh",
    "mdr",
    "mdrr",
    "ptdr",
    "jsp",
    "jpp",
    "bref",
    "coup",
    "genre",
    "grave",
    "ouais",
    "ok",
    "nan",
    "oui",
    "non",
    "bcp",
    "tkt",
    "askip",
    "perso",
    "enfin",
    "aussi",
    "meme",
    "juste",
];
/// Fewer messages say nothing.
const FEWEST_MESSAGES: usize = 20;
const MOST_MESSAGES: u64 = 600;
const MOST_TRIGRAMS: usize = 40;

static EMOJI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\p{Extended_Pictographic}|<a?:[A-Za-z0-9_]+:[0-9]+>").expect("a valid pattern")
});
static MENTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<@!?([0-9]{15,25})>").expect("a valid pattern"));

pub(super) struct Habits {
    pub user_id: String,
    /// The part of its messages sent in each hour of the week.
    pub hours: Vec<f64>,
    /// The minutes it wrote in.
    pub minutes: HashSet<i64>,
    /// How often each of [`USUAL_WORDS`] comes.
    pub words: Vec<f64>,
    /// The three letters that most often follow each other.
    pub trigrams: HashSet<String>,
    pub rhythm: Rhythm,
    pub mentions: HashSet<String>,
    pub channels: HashSet<String>,
    pub first_at: NaiveDateTime,
    pub last_at: NaiveDateTime,
}

/// Per message, but for the capitals (per letter) and the punctuation (per character).
pub(super) struct Rhythm {
    pub length: f64,
    pub emojis: f64,
    pub capitals: f64,
    pub punctuation: f64,
}

type Message = (String, NaiveDateTime, String);

/// The habits of those of `accounts` that wrote enough since, by identifier.
pub(super) async fn of(
    db: &ADb,
    guild_id: &str,
    accounts: &[&str],
    since: NaiveDateTime,
) -> Result<HashMap<String, Habits>, DbErr> {
    let mut asked = tokio::task::JoinSet::new();
    for user_id in accounts {
        // Each reads its own first messages: one query can't cut them by account.
        let messages = Entity::find()
            .filter(Column::GuildId.eq(guild_id))
            .filter(Column::AuthorId.eq(*user_id))
            .filter(Column::IsBot.eq(false))
            .filter(Column::CreatedAt.gte(since))
            .order_by_asc(Column::CreatedAt)
            .limit(MOST_MESSAGES)
            .select_only()
            .columns([Column::Content, Column::CreatedAt, Column::ChannelId])
            .into_tuple::<Message>();
        let (db, user_id) = (db.clone(), (*user_id).to_string());
        asked.spawn(async move {
            let messages = messages.all(&db).await?;
            Ok::<_, DbErr>(habits_in(user_id, &messages))
        });
    }
    let mut habits = HashMap::new();
    for found in asked.join_all().await {
        if let Some(found) = found? {
            habits.insert(found.user_id.clone(), found);
        }
    }
    Ok(habits)
}

fn habits_in(user_id: String, messages: &[Message]) -> Option<Habits> {
    let ((_, first_at, _), (_, last_at, _)) = (messages.first()?, messages.last()?);
    if messages.len() < FEWEST_MESSAGES {
        return None;
    }
    let mut hours = vec![0.0; 7 * 24];
    let mut minutes = HashSet::new();
    let mut mentions = HashSet::new();
    let mut channels = HashSet::new();
    let mut written = Written::default();
    for (content, sent_at, channel_id) in messages {
        let day = sent_at.weekday().num_days_from_sunday();
        hours[(day * 24 + sent_at.hour()) as usize] += 1.0 / messages.len() as f64;
        minutes.insert(sent_at.and_utc().timestamp().div_euclid(60));
        channels.insert(channel_id.clone());
        let named = MENTION
            .captures_iter(content)
            .map(|found| found[1].to_string());
        mentions.extend(named.filter(|id| *id != user_id));
        if !content.trim().is_empty() {
            written.read(content);
        }
    }
    Some(Habits {
        hours,
        minutes,
        words: written.words(),
        rhythm: written.rhythm(),
        trigrams: written.usual_trigrams(),
        mentions,
        channels,
        first_at: *first_at,
        last_at: *last_at,
        user_id,
    })
}

/// What the messages read so far hold.
#[derive(Default)]
struct Written {
    messages: usize,
    length: usize,
    emojis: usize,
    letters: usize,
    capitals: usize,
    punctuation: usize,
    words: usize,
    usual: HashMap<&'static str, usize>,
    /// How often each comes, and its place among them.
    trigrams: HashMap<String, (usize, usize)>,
}

impl Written {
    fn read(&mut self, content: &str) {
        self.messages += 1;
        self.length += length(content);
        self.emojis += EMOJI.find_iter(content).count();
        for c in content.chars() {
            if c.is_ascii_alphabetic() || ('À'..='ÿ').contains(&c) {
                self.letters += 1;
                self.capitals += usize::from(c.is_uppercase());
            } else if "!?.,;:".contains(c) {
                self.punctuation += 1;
            }
        }
        let plain = without_accents(content);
        let words = plain.split(|c: char| !c.is_ascii_alphanumeric());
        for word in words.filter(|word| !word.is_empty()) {
            self.words += 1;
            if let Some(usual) = USUAL_WORDS.iter().find(|usual| **usual == word) {
                *self.usual.entry(*usual).or_default() += 1;
            }
        }
        let lower = content.to_lowercase();
        let spaced: Vec<char> = lower
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .collect();
        for three in spaced.windows(3) {
            let place = self.trigrams.len();
            let known = self.trigrams.entry(three.iter().collect());
            known.or_insert((0, place)).0 += 1;
        }
    }

    fn words(&self) -> Vec<f64> {
        let often = |word| self.usual.get(word).copied().unwrap_or(0) as f64;
        let all = self.words.max(1) as f64;
        USUAL_WORDS.iter().map(|word| often(*word) / all).collect()
    }

    fn rhythm(&self) -> Rhythm {
        let part = |count: usize, of: usize| count as f64 / of.max(1) as f64;
        Rhythm {
            length: part(self.length, self.messages),
            emojis: part(self.emojis, self.messages),
            capitals: part(self.capitals, self.letters),
            punctuation: part(self.punctuation, self.length),
        }
    }

    /// The most frequent, the first met among equals.
    fn usual_trigrams(self) -> HashSet<String> {
        let mut trigrams: Vec<_> = self.trigrams.into_iter().collect();
        trigrams.sort_by_key(|(_, (times, place))| (std::cmp::Reverse(*times), *place));
        trigrams.truncate(MOST_TRIGRAMS);
        trigrams.into_iter().map(|(three, _)| three).collect()
    }
}
