//! What is shown is all in the address of the page: its links are the same address
//! with one thing changed.
use runique::{chrono::NaiveDate, prelude::*};

use super::presets;
use base_writing::format::day_of;
use guild_discord_logs::journal::{
    Source as Journal,
    periods::{Period, midnight},
};
use tools::{
    page::page_links::{link_to, query_of},
    writing::clock::Clock,
};

/// Between the values of a filter.
const SEPARATOR: char = '|';

/// What the page lists.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Staff,
    Discord,
    Changes,
    Automod,
}

/// How long it goes back.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Length {
    Week,
    Month,
    Quarter,
    /// The first day and the last one.
    Between(NaiveDate, NaiveDate),
}

/// What a view kept under a name holds.
#[derive(Clone, PartialEq)]
pub struct View {
    pub source: Source,
    pub length: Length,
    pub preset: &'static str,
    pub who: Vec<String>,
    pub modules: Vec<String>,
    pub channels: Vec<String>,
    pub search: String,
    /// The part of the period picked: `2026-12-21`, or `2026-12` for a month.
    pub day: Option<String>,
}

/// A view, and how it is shown.
#[derive(Clone)]
pub struct Address {
    pub view: View,
    /// By member instead of by day.
    pub is_by_team: bool,
    /// The kept view it comes from, empty for none.
    pub kept_id: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Asked {
    pub src: String,
    p: String,
    from: String,
    to: String,
    preset: String,
    who: String,
    #[serde(rename = "mod")]
    modules: String,
    chan: String,
    q: String,
    day: String,
    mode: String,
    kept: String,
    /// The token of a view opened by its link.
    pub view: String,
    /// The entry opened beside the list.
    pub entry: String,
    /// Where the days already shown stop.
    pub after: String,
    /// The latest entry shown, in milliseconds.
    pub since: String,
}

impl Source {
    pub const ALL: [Self; 4] = [Self::Staff, Self::Discord, Self::Changes, Self::Automod];

    /// As the addresses and the kept views write it.
    pub fn key(self) -> &'static str {
        match self {
            Self::Staff => "staff",
            Self::Discord => "discord",
            Self::Changes => "audit",
            Self::Automod => "automod",
        }
    }

    pub fn of_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|source| source.key() == key)
    }

    /// The journal of the server it reads; the two others have their own table.
    pub fn journal(self) -> Option<Journal> {
        match self {
            Self::Staff => Some(Journal::Staff),
            Self::Discord => Some(Journal::Discord),
            Self::Changes | Self::Automod => None,
        }
    }

    /// What `count` of its entries are called.
    pub fn unit(self, count: i64) -> &'static str {
        match (self, count) {
            (Self::Staff, 1) => "lgj_unit_action_one",
            (Self::Staff, _) => "lgj_unit_action_many",
            (_, 1) => "lgj_unit_event_one",
            _ => "lgj_unit_event_many",
        }
    }
}

impl Length {
    fn asked(asked: &Asked) -> Self {
        Self::of(&asked.p, day_of(&asked.from), day_of(&asked.to))
    }

    /// A week for a period nobody can read.
    pub fn of(key: &str, from: Option<NaiveDate>, to: Option<NaiveDate>) -> Self {
        match (key, from.zip(to)) {
            ("30", _) => Self::Month,
            ("90", _) => Self::Quarter,
            ("custom", Some((from, to))) => Self::Between(from.min(to), from.max(to)),
            _ => Self::Week,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Week => "7",
            Self::Month => "30",
            Self::Quarter => "90",
            Self::Between(..) => "custom",
        }
    }

    pub fn period(self, clock: &Clock) -> Period {
        match self {
            Self::Week => Period::Last(7),
            Self::Month => Period::Last(30),
            Self::Quarter => Period::Last(90),
            Self::Between(from, to) => Period::Between(
                midnight(from, &clock.zone),
                midnight(to.succ_opt().unwrap_or(to), &clock.zone),
            ),
        }
    }
}

/// The values of a filter, each one once.
fn values_in(written: &str) -> Vec<String> {
    let mut values: Vec<String> = Vec::new();
    for value in written.split(SEPARATOR).filter(|value| !value.is_empty()) {
        if !values.iter().any(|known| known == value) {
            values.push(value.to_string());
        }
    }
    values
}

impl View {
    /// All of a source, over a week.
    pub fn whole(source: Source) -> Self {
        Self {
            source,
            length: Length::Week,
            preset: presets::ALL,
            who: Vec::new(),
            modules: Vec::new(),
            channels: Vec::new(),
            search: String::new(),
            day: None,
        }
    }

    /// Without its filters, over the same period.
    pub fn unfiltered(&self) -> Self {
        Self {
            length: self.length,
            ..Self::whole(self.source)
        }
    }

    pub fn is_filtered(&self) -> bool {
        self.preset != presets::ALL || !self.search.is_empty() || self.filter_count() > 0
    }

    /// How many are on, the search left out.
    pub fn filter_count(&self) -> usize {
        self.who.len()
            + self.modules.len()
            + self.channels.len()
            + usize::from(self.preset != presets::ALL)
    }

    /// Only what isn't the usual choice, by the names of the address.
    fn fields(&self) -> Vec<(&'static str, String)> {
        let joined = |values: &[String]| values.join(&SEPARATOR.to_string());
        let mut fields = vec![];
        if self.source != Source::Staff {
            fields.push(("src", self.source.key().to_string()));
        }
        if self.length != Length::Week {
            fields.push(("p", self.length.key().to_string()));
        }
        if let Length::Between(from, to) = self.length {
            fields.push(("from", from.to_string()));
            fields.push(("to", to.to_string()));
        }
        if self.preset != presets::ALL {
            fields.push(("preset", self.preset.to_string()));
        }
        fields.push(("who", joined(&self.who)));
        fields.push(("mod", joined(&self.modules)));
        fields.push(("chan", joined(&self.channels)));
        fields.push(("q", self.search.clone()));
        fields.push(("day", self.day.clone().unwrap_or_default()));
        fields.retain(|(_, value)| !value.is_empty());
        fields
    }
}

impl Asked {
    /// `tab`: the end of `/logs/audit` or `/logs/automod`, which pick the source.
    pub fn address(&self, tab: Option<&str>) -> Address {
        let source = tab.and_then(Source::of_key);
        let source = source.or_else(|| Source::of_key(&self.src));
        let source = source.unwrap_or(Source::Staff);
        let is_day = (7..=10).contains(&self.day.len())
            && self.day.bytes().all(|b| b.is_ascii_digit() || b == b'-');
        Address {
            view: View {
                source,
                length: Length::asked(self),
                preset: presets::asked(source, &self.preset),
                who: values_in(&self.who),
                modules: values_in(&self.modules),
                channels: values_in(&self.chan),
                search: self.q.trim().to_string(),
                day: is_day.then(|| self.day.clone()),
            },
            is_by_team: self.mode == "team",
            kept_id: self.kept.clone(),
        }
    }
}

impl Address {
    pub fn fields(&self) -> Vec<(&'static str, String)> {
        let mut fields = self.view.fields();
        if self.is_by_team {
            fields.push(("mode", "team".to_string()));
        }
        if !self.kept_id.is_empty() {
            fields.push(("kept", self.kept_id.clone()));
        }
        fields
    }

    /// `path` of the server's dashboard for what is shown, `more` added to it.
    pub fn to(&self, guild_id: &str, path: &str, more: &[(&'static str, &str)]) -> String {
        let fields = self.fields();
        let mut values: Vec<(&str, &str)> = fields
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        values.extend_from_slice(more);
        format!("{}{}", link_to(guild_id, path), query_of(&values))
    }

    /// The page once `change` is made.
    pub fn with(&self, guild_id: &str, change: impl FnOnce(&mut Self)) -> String {
        let mut changed = self.clone();
        change(&mut changed);
        changed.to(guild_id, super::PATH, &[])
    }
}
