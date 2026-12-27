//! « Ask your question »: the search of the statistics (Ctrl J). A sentence is
//! read in the browser (`components/analytics/questions/`), which composes a
//! small report from the answers of the API, then leads to the view it is
//! about. The page gives it the views, the period and the filters of the
//! moment, and its texts.
use runique::prelude::{serde_json, *};

use crate::question_texts::SAID;
use dashboard_frame::people::shown_members::MemberFiles;
use server_analytics_frame::{filters::Period, overview::Ask, sections::SECTIONS};
use tools::{
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

/// What a member's file is written in place of, in its address.
const MEMBER: &str = "MEMBER";

/// What `analytics_questions` of `components/analytics/questions.html` holds:
/// the JSON `questions/ask.js` reads.
#[derive(Serialize)]
pub struct Questions {
    asked: String,
    /// Has the bot send a report in a channel.
    may_share: bool,
}

/// What `questions/ask.js` reads.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Search<'a> {
    api: &'a str,
    channel_sheets: String,
    compare: bool,
    end: Option<&'a str>,
    /// The filters of the page, as the bot reads them, the period apart.
    filters: &'a str,
    include_bots: bool,
    /// The most days the free plan reads, which has no custom period.
    limit: Option<u32>,
    may_alert: bool,
    member_file: Option<String>,
    member_mark: &'static str,
    period: String,
    site: String,
    start: Option<&'a str>,
    texts: &'static Texts,
    views: Vec<View>,
    zone: &'static str,
}

#[derive(Serialize)]
struct View {
    href: String,
    id: &'static str,
    section: String,
    title: String,
}

/// The search, as the page of the moment sets it.
pub fn load(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Questions {
    let settings = ask.settings;
    let guild_id = ask.visit.guild_id();
    // Where a view is, the period left out: the report has its own.
    let without_period = [("period", None), ("from", None), ("to", None)];
    let views = SECTIONS
        .iter()
        .flat_map(|section| {
            section.views.iter().map(|view| View {
                href: settings.href(view.id, &without_period),
                id: view.id,
                section: text(section.label),
                title: text(view.label),
            })
        })
        .collect();
    let (period, all) = (settings.period_query(), settings.query());
    let applied = settings.applied.as_ref();
    let search = Search {
        api: &ask.api,
        channel_sheets: link_to(guild_id, "/analytics/channels/"),
        compare: settings.compare,
        end: applied.map(|(_, end)| end.as_str()),
        filters: all
            .strip_prefix(period.as_str())
            .unwrap_or_default()
            .trim_start_matches('&'),
        include_bots: settings.include_bots,
        limit: settings.limit,
        may_alert: ask.visit.member.access.can_manage_settings(),
        member_file: members.show(MEMBER, None, None).file,
        member_mark: MEMBER,
        period: match settings.period {
            Period::Days(days) => days.to_string(),
            Period::Custom => "custom".to_string(),
        },
        site: format!("/api/site-admin/{guild_id}"),
        start: applied.map(|(start, _)| start.as_str()),
        texts: kept_texts(SAID),
        views,
        zone: ask.zone.name(),
    };
    Questions {
        may_share: search.may_alert,
        asked: serde_json::to_string(&search).unwrap_or_default(),
    }
}
