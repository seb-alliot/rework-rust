//! Every message that got there, whatever became of it.
use runique::prelude::*;

use super::{
    Asked, address,
    answer::Page,
    cards::{Card, Reader},
    overview::until_one_gets_there,
};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::visit::member_visit::Visit;
use guild_starboard::showing::gallery;
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::measures::PageTab,
    forms::form_choices::{Select, SelectOption},
    page::page_links::query_of,
    writing::translated_texts::{text, text_with},
};

const PERIODS: [(&str, &str); 3] = [
    ("week", "starboard_period_week"),
    ("month", "starboard_period_month"),
    ("all", "starboard_period_all"),
];
const SORTS: [(&str, &str); 2] = [
    ("recent", "starboard_sort_recent"),
    ("score", "starboard_sort_score"),
];
/// The usual ones, which the address leaves out.
const USUAL_PERIOD: &str = "all";
const USUAL_SORT: &str = "recent";

#[derive(Serialize)]
pub struct Entries {
    address: String,
    channels: Select,
    /// The filters the choice of a channel keeps.
    kept: Vec<(&'static str, String)>,
    periods: Vec<PageTab>,
    sorts: Vec<PageTab>,
    member: Option<OneMember>,
    /// `None` when it can't be read.
    cards: Option<Vec<Card>>,
    /// What to say when there is none; empty when the filters are why.
    none: String,
    more: Option<String>,
}

/// Whose messages are shown.
#[derive(Serialize)]
struct OneMember {
    label: String,
    everyone: String,
}

/// The filters of the address, once read.
#[derive(Clone, Copy)]
struct Filters<'a> {
    guild_id: &'a str,
    period: &'static str,
    sort: &'static str,
    channel: &'a str,
    member: &'a str,
}

fn known(names: &[(&'static str, &str)], usual: &'static str, asked: Option<&str>) -> &'static str {
    let found = names.iter().find(|(name, _)| Some(*name) == asked);
    found.map_or(usual, |(name, _)| name)
}

/// The id asked, or nothing when it can't be one.
fn id_in(asked: &Option<String>) -> &str {
    let asked = asked.as_deref();
    asked.filter(|id| is_discord_id(id)).unwrap_or_default()
}

pub async fn load(visit: &Visit, threshold: i64, reader: &Reader<'_>, asked: &Asked) -> Entries {
    let channel = id_in(&asked.channel);
    let member = id_in(&asked.member);
    let filters = Filters {
        guild_id: reader.guild_id,
        period: known(&PERIODS, USUAL_PERIOD, asked.period.as_deref()),
        sort: known(&SORTS, USUAL_SORT, asked.sort.as_deref()),
        channel,
        member,
    };
    let query = query_of(&[
        ("period", filters.period),
        ("sort", filters.sort),
        ("channelId", filters.channel),
        ("authorId", filters.member),
        ("cursor", asked.cursor.as_deref().unwrap_or_default()),
    ]);
    let page = read_answer::<Page>(async {
        let query = query_in(&format!("/starboard/entries{query}"))?;
        Ok::<_, Failure>(gallery::read(visit.engine(), visit.member.clone(), query).await)
    })
    .await;
    let is_filtered = filters.period != USUAL_PERIOD || !channel.is_empty() || !member.is_empty();
    Entries {
        address: address(filters.guild_id, "/entries", &[]),
        channels: filters.channels(reader),
        kept: filters
            .in_address("")
            .into_iter()
            .filter(|(name, value)| *name != "channel" && !value.is_empty())
            .map(|(name, value)| (name, value.to_string()))
            .collect(),
        periods: links(&PERIODS, filters.period, |period| {
            Filters { period, ..filters }.to("")
        }),
        sorts: links(&SORTS, filters.sort, |sort| {
            Filters { sort, ..filters }.to("")
        }),
        member: (!member.is_empty()).then(|| {
            let first = page.as_ref().and_then(|page| page.entries.first());
            let name = match first {
                Some(entry) => {
                    reader
                        .author(member, entry.author_name.as_deref(), None)
                        .name
                }
                None => member.to_string(),
            };
            OneMember {
                label: text_with("starboard_member_filter", &[("name", &name)]),
                everyone: Filters {
                    member: "",
                    ..filters
                }
                .to(""),
            }
        }),
        none: if is_filtered {
            String::new()
        } else {
            until_one_gets_there(threshold)
        },
        more: page
            .as_ref()
            .and_then(|page| page.next_cursor.as_deref())
            .map(|cursor| filters.to(cursor)),
        cards: page.map(|page| {
            let entries = page.entries.into_iter();
            entries.map(|entry| reader.card(entry)).collect()
        }),
    }
}

/// The links that change one of the filters.
fn links(
    names: &[(&'static str, &str)],
    shown: &str,
    to: impl Fn(&'static str) -> String,
) -> Vec<PageTab> {
    names
        .iter()
        .map(|&(name, label)| PageTab {
            label: text(label),
            icon: "",
            href: to(name),
            active: name == shown,
        })
        .collect()
}

impl<'a> Filters<'a> {
    fn in_address(&self, cursor: &'a str) -> [(&'static str, &'a str); 5] {
        let unusual = |name, usual| if name == usual { "" } else { name };
        [
            ("period", unusual(self.period, USUAL_PERIOD)),
            ("sort", unusual(self.sort, USUAL_SORT)),
            ("channel", self.channel),
            ("member", self.member),
            ("cursor", cursor),
        ]
    }

    fn to(&self, cursor: &str) -> String {
        address(self.guild_id, "/entries", &self.in_address(cursor))
    }

    fn channels(&self, reader: &Reader) -> Select {
        let option = |value: &str, label: String| SelectOption {
            value: value.to_string(),
            label,
            picked: value == self.channel,
        };
        let mut options = vec![option("", text("starboard_channel_filter_all"))];
        let known = reader.channels.iter();
        options.extend(known.map(|channel| option(&channel.id, channel.name.clone())));
        // A thread, or a channel since deleted.
        if !options.iter().any(|option| option.picked) {
            options.push(option(self.channel, reader.channel(Some(self.channel))));
        }
        Select {
            name: "channel",
            label: text("starboard_channel_filter_label"),
            options,
        }
    }
}
