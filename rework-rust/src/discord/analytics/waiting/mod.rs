//! What is counted, added up in memory for all the tables at once: a listener adds to it
//! without waiting, and it is written every minute. The bot stopped, or the module given
//! back to the TypeScript bot, what is there is still written.
//!
//! A table of more: its counts in `tables/`, its lines in [`Waiting`], and its name in
//! [`writing::write`].
mod authors;
mod signals;
mod tables;
mod writing;

use std::sync::{Mutex, MutexGuard, Once};

use runique::{chrono::Timelike, prelude::*, tokio::sync::Notify};
use twilight_model::util::Timestamp;

use self::{
    authors::Authors,
    signals::Signal,
    tables::{
        channels::{ChannelDay, MessageDay},
        conversations::{ExchangeDay, ResponseDay},
        items::{ItemDay, Side},
        mass_pings::MassPing,
        members::{GainDay, MemberDay, MemberHour, PairDay, RoleDay},
        servers::{ServerDay, ServerHour},
        words::WordDay,
    },
};
pub use self::{
    tables::{bridges::BridgeDay, content::ContentDay, items::ItemKind},
    writing::{turn, write_apart},
};
use crate::{
    asset_sources,
    conversations::{
        mass_pings::{MeasuredPing, Ping},
        turns::EndedTurn,
    },
};
use base_locks::LockAnyway;

const PERIOD: Duration = Duration::from_secs(60);
/// Past these, they are written without waiting for the minute.
const MOST_WORDS: usize = 20_000;
const MOST_CONTENT: usize = 50_000;
const MOST_CONVERSATIONS: usize = 50_000;

/// Too much waits: what writes doesn't wait any longer.
static IS_FULL: Notify = Notify::const_new();

/// In UTC, from milliseconds.
pub fn date_of(millis: i64) -> NaiveDateTime {
    DateTime::from_timestamp_millis(millis)
        .unwrap_or_else(Utc::now)
        .naive_utc()
}

/// The day and the hour something is counted in, both in UTC as in all these tables.
#[derive(Clone, Copy)]
pub struct Moment {
    day: NaiveDate,
    hour: i32,
}

impl Moment {
    pub fn now() -> Self {
        Self::at(Utc::now().naive_utc())
    }

    /// When Discord says it happened.
    pub fn of(time: Timestamp) -> Self {
        let time = DateTime::from_timestamp(time.as_secs(), 0);
        time.map_or_else(Self::now, |time| Self::at(time.naive_utc()))
    }

    pub fn at(time: NaiveDateTime) -> Self {
        Self {
            day: time.date(),
            hour: i32::try_from(time.hour()).unwrap_or(0),
        }
    }
}

/// Where a message counts, and for whom.
#[derive(Clone, Copy)]
pub struct Place {
    pub guild: u64,
    /// That of the thread, for a message in one.
    pub channel: u64,
    pub member: u64,
}

/// The lines of each table, by their key.
#[derive(Default)]
pub struct Waiting {
    server_days: HashMap<(u64, NaiveDate), ServerDay>,
    server_hours: HashMap<(u64, NaiveDate, i32), ServerHour>,
    channel_days: HashMap<(u64, u64, NaiveDate), ChannelDay>,
    member_days: HashMap<(u64, u64, NaiveDate), MemberDay>,
    member_hours: HashMap<(u64, u64, NaiveDate, i32), MemberHour>,
    gain_days: HashMap<(u64, u64, NaiveDate), GainDay>,
    /// By server, member then role.
    role_days: HashMap<(u64, u64, u64, NaiveDate), RoleDay>,
    /// By server then the two members, the smaller number first.
    pair_days: HashMap<(u64, u64, u64, NaiveDate), PairDay>,
    /// By server, channel then message.
    message_days: HashMap<(u64, u64, u64, NaiveDate), MessageDay>,
    word_days: HashMap<(u64, NaiveDate, String), WordDay>,
    /// By server, day, channel then member.
    content_days: HashMap<(u64, NaiveDate, u64, u64), ContentDay>,
    item_days: HashMap<(u64, NaiveDate, ItemKind, String, Side), ItemDay>,
    /// By server, day then channel.
    response_days: HashMap<(u64, NaiveDate, u64), ResponseDay>,
    /// By server, day, who speaks then to whom.
    exchange_days: HashMap<(u64, NaiveDate, u64, u64), ExchangeDay>,
    mass_pings: HashMap<(u64, Ping), MassPing>,
    /// By bridge, day, server then channel.
    bridge_days: HashMap<(String, NaiveDate, String, String), BridgeDay>,
    signals: HashMap<(u64, u64), Signal>,
    authors: Authors,
}

impl Waiting {
    pub fn server_day(&mut self, guild: u64, moment: Moment) -> &mut ServerDay {
        self.server_days.entry((guild, moment.day)).or_default()
    }

    pub fn server_hour(&mut self, guild: u64, moment: Moment) -> &mut ServerHour {
        let key = (guild, moment.day, moment.hour);
        self.server_hours.entry(key).or_default()
    }

    pub fn channel_day(&mut self, guild: u64, channel: u64, moment: Moment) -> &mut ChannelDay {
        let key = (guild, channel, moment.day);
        self.channel_days.entry(key).or_default()
    }

    /// A message in the channel, by a member who may have written there already.
    pub fn add_message(&mut self, guild: u64, channel: u64, author: u64, moment: Moment) {
        let key = (guild, channel, moment.day);
        let authors = self.authors.with(key, author);
        let line = self.channel_days.entry(key).or_default();
        line.messages += 1;
        // A message of the day before may come last, when its authors are forgotten.
        line.authors = Ord::max(line.authors, authors);
    }

    pub fn member_day(&mut self, guild: u64, member: u64, moment: Moment) -> &mut MemberDay {
        let key = (guild, member, moment.day);
        self.member_days.entry(key).or_default()
    }

    pub fn member_hour(&mut self, guild: u64, member: u64, moment: Moment) -> &mut MemberHour {
        let key = (guild, member, moment.day, moment.hour);
        self.member_hours.entry(key).or_default()
    }

    pub fn gain_day(&mut self, guild: u64, member: u64, moment: Moment) -> &mut GainDay {
        let key = (guild, member, moment.day);
        self.gain_days.entry(key).or_default()
    }

    pub fn add_role(&mut self, guild: u64, member: u64, role: u64, moment: Moment) {
        let key = (guild, member, role, moment.day);
        self.role_days.entry(key).or_default().gains += 1;
    }

    /// A minute two members spent in the same voice channel.
    pub fn add_minute_together(&mut self, guild: u64, one: u64, other: u64, moment: Moment) {
        let key = (
            guild,
            Ord::min(one, other),
            Ord::max(one, other),
            moment.day,
        );
        self.pair_days.entry(key).or_default().minutes += 1;
    }

    /// `change` is negative for a reaction taken off.
    pub fn add_message_reaction(
        &mut self,
        (guild, channel, message): (u64, u64, u64),
        change: i32,
        moment: Moment,
    ) {
        let key = (guild, channel, message, moment.day);
        self.message_days.entry(key).or_default().reactions += change;
    }

    /// The member reacted: they are there, even if they never write.
    pub fn add_sign_of_life(&mut self, guild: u64, member: u64, at: NaiveDateTime) {
        let signal = self.signals.entry((guild, member)).or_default();
        signal.reactions += 1;
        signal.reacted_at = at;
    }

    pub fn add_word(&mut self, guild: u64, word: String, moment: Moment) {
        let key = (guild, moment.day, word);
        self.word_days.entry(key).or_default().times += 1;
    }

    pub fn content_day(&mut self, place: Place, moment: Moment) -> &mut ContentDay {
        let key = (place.guild, moment.day, place.channel, place.member);
        self.content_days.entry(key).or_default()
    }

    /// One more use of an emoji, a sticker or a site.
    pub fn add_item(&mut self, place: Place, kind: ItemKind, key: &str, moment: Moment) {
        for side in [Side::Channel(place.channel), Side::Member(place.member)] {
            let line = (place.guild, moment.day, kind, key.to_string(), side);
            self.item_days.entry(line).or_default().uses += 1;
        }
    }

    /// Counted the day it was opened.
    pub fn add_turn(&mut self, turn: EndedTurn) {
        let day = date_of(turn.at).date();
        let key = (turn.guild, day, turn.channel);
        self.response_days.entry(key).or_default().add(turn.seconds);
    }

    /// What the first member says to the second.
    pub fn exchange_day(
        &mut self,
        guild: u64,
        (member, target): (u64, u64),
        moment: Moment,
    ) -> &mut ExchangeDay {
        let key = (guild, moment.day, member, target);
        self.exchange_days.entry(key).or_default()
    }

    pub fn add_mass_ping(&mut self, measured: MeasuredPing) {
        let line = MassPing {
            is_measured: true,
            before: measured.before,
            after: measured.after,
        };
        self.mass_pings
            .insert((measured.guild, measured.ping), line);
    }

    pub fn bridge_day(
        &mut self,
        bridge_id: &str,
        (guild_id, channel_id): (&str, &str),
        moment: Moment,
    ) -> &mut BridgeDay {
        let bridge = bridge_id.to_string();
        let key = (
            bridge,
            moment.day,
            guild_id.to_string(),
            channel_id.to_string(),
        );
        self.bridge_days.entry(key).or_default()
    }

    pub fn word_lines(&self) -> usize {
        self.word_days.len()
    }

    fn is_full(&self) -> bool {
        self.word_days.len() >= MOST_WORDS
            || self.content_days.len() + self.item_days.len() >= MOST_CONTENT
            || self.response_days.len() + self.exchange_days.len() >= MOST_CONVERSATIONS
    }
}

static WAITING: LazyLock<Mutex<Waiting>> = LazyLock::new(Mutex::default);

fn waiting() -> MutexGuard<'static, Waiting> {
    WAITING.lock_anyway()
}

/// Counts what `add` says, in one go. To call once the server was found to agree.
pub fn count(engine: &AEngine, add: impl FnOnce(&mut Waiting)) {
    static IS_KEPT_WRITTEN: Once = Once::new();

    IS_KEPT_WRITTEN.call_once(|| {
        let db = engine.db.clone();
        tokio::spawn(keep_written(db));
    });
    let is_full = {
        let mut waiting = waiting();
        add(&mut waiting);
        waiting.is_full()
    };
    if is_full {
        IS_FULL.notify_one();
    }
}

async fn keep_written(db: ADb) {
    let mut is_stuck = false;
    loop {
        if is_stuck {
            tokio::time::sleep(PERIOD).await;
        } else {
            // On time, or as soon as too much waits.
            let _ = tokio::time::timeout(PERIOD, IS_FULL.notified()).await;
        }
        writing::write(&db).await;
        asset_sources::write_noted(&db).await;
        // The database is away: asking it at every message wouldn't bring it back.
        is_stuck = waiting().is_full();
    }
}

/// Writes all that waits, when the bot stops. What the database refused is tried once
/// more: there is no next minute.
pub async fn write_before_stop(engine: &AEngine) {
    writing::write(&engine.db).await;
    writing::write(&engine.db).await;
    asset_sources::write_noted(&engine.db).await;
}
