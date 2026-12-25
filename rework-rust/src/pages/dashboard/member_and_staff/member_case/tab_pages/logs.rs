//! The tab « Logs »: what the journals say of the member. They all come with the
//! file: `member_case.js` filters them where they are.
use runique::prelude::*;

use crate::member_case::{Case, said};
use base::common::writing::format::name_sort_key;
use dashboard_frame::visit::server_choices;
use page_journal_table::details::{Details, Names};
use tools::{
    forms::form_choices,
    writing::local_dates::{LocalDate, Written},
};

#[derive(Serialize)]
pub struct LogsTab {
    modules: Vec<String>,
    sources: Vec<String>,
    /// `{shown}` and `{total}` are written by the script.
    count: String,
    logs: Vec<ShownLog>,
}

#[derive(Serialize)]
struct ShownLog {
    action: String,
    module: String,
    source: String,
    date: LocalDate,
    /// The instant, to filter and sort by.
    at: i64,
    /// What the search reads.
    searched: String,
    channel: Option<String>,
    details: Option<Details>,
}

impl LogsTab {
    pub async fn of(case: &Case<'_>) -> Self {
        let logs = &case.file.logs;
        let (channels, roles) = tokio::join!(
            server_choices::writable_channels(case.visit),
            server_choices::roles(case.visit),
        );
        let by_id = |places: Option<Vec<form_choices::Choice>>, sign: char| {
            let places = places.unwrap_or_default().into_iter();
            places
                .map(|place| (place.id, place.name.trim_start_matches(sign).to_string()))
                .collect()
        };
        // The members mentioned are those the graph names.
        let people = &case.file.interaction_graph.nodes;
        let names = Names {
            guild_id: case.visit.guild_id().to_string(),
            channels: by_id(channels, '#'),
            roles: by_id(roles, '@'),
            members: people
                .iter()
                .map(|node| (node.id.clone(), node.label.clone()))
                .collect(),
        };
        Self {
            modules: values(logs.iter().map(|log| log.module.as_str())),
            sources: values(logs.iter().map(|log| log.source.as_str())),
            count: said::shown_count_text(logs.len()),
            logs: logs
                .iter()
                .map(|log| {
                    let written = log.details.as_deref().filter(|details| !details.is_empty());
                    let details = written
                        .map(|details| Details::of(details, log.channel_id.as_deref(), &names));
                    let channel = details.as_ref().and_then(Details::channel_id);
                    ShownLog {
                        action: log.action.clone(),
                        module: log.module.clone(),
                        source: log.source.clone(),
                        date: LocalDate::of(&log.date, Written::Precise, case.zone),
                        at: log.date.timestamp_millis(),
                        searched: [
                            log.action.as_str(),
                            log.module.as_str(),
                            log.source.as_str(),
                            written.unwrap_or_default(),
                        ]
                        .join("\n")
                        .to_lowercase(),
                        channel: channel.map(|id| said::channel(id, &names.channels)),
                        details,
                    }
                })
                .collect(),
        }
    }
}

fn values<'a>(of: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut values: Vec<String> = of
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .collect();
    values.sort_by_cached_key(|value| name_sort_key(value));
    values.dedup();
    values
}
