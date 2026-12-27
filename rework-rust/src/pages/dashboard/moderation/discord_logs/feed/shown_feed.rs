//! All of what the page shows under its search.
use runique::prelude::*;

use super::{
    EXPAND_PATH, EXPORT_PATH, PATH,
    activity_strip::{Field, Strip, hidden_fields},
    address::{Address, Length, Source},
    days::{Days, More, ShownDay, ShownDays},
    desk::Desk,
    entries::LogEntry,
    entry_detail::Detail,
    export::FileChoices,
    filter_menus::{Chip, FilterMenus, chips},
    parts::News,
    reading::{Listing, MOST_READ, Reader, may_read},
    saved_views::ViewsMenu,
    team_grid::TeamGrid,
};
use base_web::{public_address::api_url, response::Failure};
use guild_discord_logs::{journal::activity::Activity, structural_changes};
use tools::{
    page::{page_links::link_to, transcript_window::Proposed},
    writing::translated_texts::{number, text, text_with},
};

const SETTINGS_PATH: &str = "/logs/settings";
/// Shown first.
const FIRST_DAYS: usize = 3;

/// As `logs_feed` of `components/logs/feed.html` takes it.
#[derive(Serialize)]
pub struct Feed {
    address: String,
    query: String,
    state: Vec<Field>,
    status: String,
    mode: &'static str,
    is_capture_off: bool,
    chips: Vec<Chip>,
    clear_address: String,
    news: Option<News>,
    tools: Tools,
    filters: FilterMenus,
    views: ViewsMenu,
    activity: Strip,
    days: Vec<ShownDay>,
    more: Option<More>,
    team: Option<TeamGrid>,
    is_filtered: bool,
    longer: Option<Longer>,
    detail: Option<Detail>,
    expand: Expand,
}

#[derive(Serialize)]
struct Tools {
    time_address: String,
    team_address: String,
    configure_address: String,
    quick_address: String,
    transcript_address: Option<String>,
    link: String,
    refresh_address: String,
    settings: Option<String>,
}

/// A longer period, once all of this one is shown.
#[derive(Serialize)]
struct Longer {
    note: String,
    label: String,
    address: String,
}

#[derive(Serialize)]
struct Expand {
    is_on: bool,
    address: String,
}

impl Desk<'_> {
    /// What the view holds: every entry of the period when they are counted here or shown
    /// by member, else the first days.
    async fn read_view(
        &self,
        reader: &Reader<'_>,
        is_by_team: bool,
    ) -> Result<(Activity, Listing), Failure> {
        if !may_read(self.visit, self.db, reader.view.source).await? {
            return Ok((reader.counted(&[], 0), Listing::default()));
        }
        if is_by_team || reader.is_read_whole() {
            let entries = reader.whole(reader.span, MOST_READ).await?;
            let activity = reader.activity(Some(&entries)).await?;
            let listing = Listing {
                entries,
                next: None,
            };
            return Ok((activity, listing));
        }
        Ok(tokio::try_join!(
            reader.activity(None),
            reader.days(None, FIRST_DAYS)
        )?)
    }

    /// `opened`: the entry to show beside the list, empty for none.
    pub fn feed(
        &self,
        mut address: Address,
        opened: &str,
    ) -> impl Future<Output = Result<Feed, Failure>> {
        Box::pin(async move {
            let source = address.view.source;
            let reader = self.reader(&address);
            let mut parts = reader.span.parts(&self.clock.zone).into_iter();
            let day = address.view.day.as_deref();
            if day.is_some() && !parts.any(|part| Some(part.key.as_str()) == day) {
                address.view.day = None;
            }
            let reader = self.reader(&address);
            let read = self.read_view(&reader, address.is_by_team);
            let capture = async {
                if source != Source::Changes {
                    return Ok(true);
                }
                structural_changes::are_kept(self.db, self.guild_id()).await
            };
            let (read, views, is_captured, mut names) =
                tokio::join!(read, self.kept_views(), capture, self.names());
            let (activity, mut listing) = read?;
            let views = views?;

            let mut team = None;
            if address.is_by_team {
                names.name_members(self.visit, listing.entries.iter()).await;
                let entries = &listing.entries;
                team = Some(TeamGrid::of(
                    entries,
                    &activity,
                    &address,
                    &names,
                    &self.clock,
                ));
            }
            let window = reader.window();
            listing
                .entries
                .retain(|entry| entry.at >= window.from && entry.at < window.to);
            let newest = listing.entries.first().map(|entry| entry.at);
            let menus = FilterMenus::of(&address, &listing.entries, activity.total, &names);
            let mut loaded = period_of(listing.entries.iter());
            let days = Days::of(listing, FIRST_DAYS, &self.clock);
            if !address.is_by_team {
                loaded = period_of(days.entries());
            }
            let mut shown = ShownDays::default();
            if !address.is_by_team {
                names.name_members(self.visit, days.entries()).await;
                shown = days.show(&address, opened, &names, &self.clock);
            }
            let guild_id = self.guild_id();
            let user_id = &self.visit.member.session.user_id;
            let is_past = window.to < self.clock.now;
            let clear_address = address.with(guild_id, |address| {
                address.view = address.view.unfiltered();
                address.kept_id.clear();
            });
            let is_at_end = !shown.days.is_empty() && days.is_last();
            Ok(Feed {
                address: link_to(guild_id, PATH),
                query: address.view.search.clone(),
                state: hidden_fields(address.fields(), &["q"]),
                status: text_with("lgj_status_results", &[("n", &number(activity.total))]),
                mode: if address.is_by_team { "team" } else { "time" },
                is_capture_off: !is_captured?,
                chips: chips(&address, &names),
                clear_address,
                news: newest
                    .filter(|_| !is_past)
                    .map(|newest| self.news_of(&address, newest, 0)),
                tools: self.tools(&address, loaded),
                filters: menus,
                views: ViewsMenu::of(&views, &address, user_id, guild_id),
                activity: Strip::of(&activity, &address, guild_id, &self.clock),
                days: shown.days,
                more: shown.more,
                team,
                is_filtered: address.view.is_filtered(),
                longer: is_at_end.then(|| longer(&address, guild_id)).flatten(),
                detail: self.detail(&address, opened).await?,
                expand: Expand {
                    is_on: self.always_expands,
                    address: link_to(guild_id, EXPAND_PATH),
                },
            })
        })
    }

    /// `loaded`: when the first and the last entries read were written.
    fn tools(&self, address: &Address, loaded: Option<(DateTime<Utc>, DateTime<Utc>)>) -> Tools {
        let guild_id = self.guild_id();
        let here = address.to(guild_id, PATH, &[]);
        let choices = FileChoices::usual().fields();
        let settings = self.may_configure.then(|| link_to(guild_id, SETTINGS_PATH));
        Tools {
            time_address: address.with(guild_id, |address| address.is_by_team = false),
            team_address: address.with(guild_id, |address| address.is_by_team = true),
            configure_address: address.to(guild_id, EXPORT_PATH, &[]),
            quick_address: address.to(guild_id, &format!("{EXPORT_PATH}/file"), &choices),
            transcript_address: self.may_transcribe.then(|| {
                let channel_id = match address.view.channels.as_slice() {
                    [channel_id] => Some(channel_id.as_str()),
                    _ => None,
                };
                Proposed {
                    period: loaded.map(|(from, to)| (from, to + Duration::from_secs(1))),
                    channel_id: channel_id.filter(|_| loaded.is_some()),
                    member: None,
                }
                .address(guild_id)
            }),
            link: format!("{}{here}", api_url()),
            refresh_address: here,
            settings,
        }
    }
}

fn period_of<'a>(
    entries: impl Iterator<Item = &'a LogEntry>,
) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    entries.map(|entry| entry.at).fold(None, |period, at| {
        let (from, to) = period.unwrap_or((at, at));
        Some((Ord::min(from, at), Ord::max(to, at)))
    })
}

fn longer(address: &Address, guild_id: &str) -> Option<Longer> {
    let (period, label, length) = match address.view.length {
        Length::Week => ("lgj_period_7", "lgj_see_30", Length::Month),
        Length::Month => ("lgj_period_30", "lgj_see_90", Length::Quarter),
        Length::Quarter | Length::Between(..) => return None,
    };
    Some(Longer {
        note: text_with("lgj_end_note", &[("period", &text(period))]),
        label: text(label),
        address: address.with(guild_id, |address| {
            address.view.length = length;
            address.view.day = None;
        }),
    })
}
