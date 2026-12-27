//! The parts of the page asked for alone: the days before, what came since, an entry.
use runique::prelude::*;

use super::{
    NEWS_PATH, PATH,
    address::Address,
    days::{Days, ShownDays},
    desk::Desk,
    entry_detail::Detail,
    reading::{find, may_read},
};
use base_web::response::Failure;
use guild_discord_logs::journal::periods::{Span, Unit, midnight};
use tools::{page::transcript_window::Proposed, writing::translated_texts::counted};

/// Shown each time more is asked for.
const MORE_DAYS: usize = 2;
/// What a transcript of an entry takes on each side of it.
const AROUND_ENTRY: Duration = Duration::from_secs(30 * 60);
const MOST_RELATED: usize = 3;
/// Read to find what the same person did that day.
const MOST_OF_DAY: u64 = 500;

/// What the bot says has changed when it writes in the logs: it has no word for the logs
/// themselves.
const REASONS: &str = "clans_updated tickets_updated lottery_updated events_updated \
    sanctions_updated meetings_updated planning_updated notifications_updated \
    banned_words_updated emoji_bans_updated tag_automod_updated role_access_updated \
    drops_updated clan_bets_updated";

/// As `logs_news` takes it.
#[derive(Serialize)]
pub struct News {
    label: Option<String>,
    address: String,
    feed_address: String,
    reasons: &'static str,
}

impl Desk<'_> {
    /// The days under `cursor`.
    pub async fn more_days(&self, address: &Address, cursor: &str) -> Result<ShownDays, Failure> {
        if !may_read(self.visit, self.db, address.view.source).await? {
            return Ok(ShownDays::default());
        }
        let reader = self.reader(address);
        let (listing, mut names) = tokio::join!(reader.days(Some(cursor), MORE_DAYS), self.names());
        let days = Days::of(listing?, MORE_DAYS, &self.clock);
        names.name_members(self.visit, days.entries()).await;
        Ok(days.show(address, "", &names, &self.clock))
    }

    /// How many entries came after `since`.
    pub async fn news(&self, address: &Address, since: DateTime<Utc>) -> Result<News, Failure> {
        let count = if may_read(self.visit, self.db, address.view.source).await? {
            self.reader(address).count_since(since).await?
        } else {
            0
        };
        Ok(self.news_of(address, since, count))
    }

    pub fn news_of(&self, address: &Address, since: DateTime<Utc>, count: u64) -> News {
        let guild_id = self.guild_id();
        let since = since.timestamp_millis().to_string();
        let count = i64::try_from(count).unwrap_or(i64::MAX);
        News {
            label: (count > 0).then(|| counted(count, "lgj_new_one", "lgj_new_many")),
            address: address.to(guild_id, NEWS_PATH, &[("since", &since)]),
            feed_address: address.to(guild_id, PATH, &[]),
            reasons: REASONS,
        }
    }

    /// The entry `id`, with what the same person did that day in the view.
    pub async fn detail(&self, address: &Address, id: &str) -> Result<Option<Detail>, Failure> {
        let source = address.view.source;
        if id.is_empty() || !may_read(self.visit, self.db, source).await? {
            return Ok(None);
        }
        let found = find(self.db, self.guild_id(), source, id).await?;
        // The one of the other journal may be closed to this member.
        let Some((entry, _)) = found.filter(|(_, found)| *found == source) else {
            return Ok(None);
        };
        let day = self.clock.date(&entry.at);
        let next = day.succ_opt().unwrap_or(day);
        let whole_day = Span {
            from: midnight(day, &self.clock.zone),
            to: midnight(next, &self.clock.zone),
            unit: Unit::Day,
        };
        let reader = self.reader(address);
        let (related, mut names) = tokio::join!(reader.whole(whole_day, MOST_OF_DAY), self.names());
        let mut related = related?;
        related.retain(|other| other.id != entry.id && other.is_by_same(&entry));
        related.truncate(MOST_RELATED);
        let named = related.iter().chain([&entry]);
        names.name_members(self.visit, named).await;
        let transcript_address = self.may_transcribe.then(|| {
            let actor = &entry.actor;
            Proposed {
                channel_id: entry.channel_id.as_deref(),
                member: actor.id.as_deref().map(|id| (id, actor.name.as_str())),
                ..Proposed::around(entry.at, AROUND_ENTRY)
            }
            .address(self.guild_id())
        });
        Ok(Some(Detail::of(
            entry,
            &related,
            address,
            transcript_address,
            &names,
            &self.clock,
        )))
    }
}
