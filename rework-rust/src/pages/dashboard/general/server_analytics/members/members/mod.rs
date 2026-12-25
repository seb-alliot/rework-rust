//! Members, under the active members: the curve card (headcount, arrivals,
//! departures, balance, online, holders of the server's tag), then where the
//! arrivals come from (kind of source, links, inviters and the share still
//! here), the quality of the newcomers (age of the accounts, onboarding,
//! departures within 24 h), the roles. It follows the period alone.
mod arrivals;
mod bot_answers;
mod metrics;

use runique::prelude::*;

use arrivals::{
    Age, Bar, InviterRow, LinkRow, Tile, ages, kinds, link_row, quality, still_here_text,
};
use bot_answers::{Answer, TagAnswer};
use dashboard_frame::people::shown_members::MemberFiles;
use guild_analytics::headcount::members_overview;
use metrics::metrics;
use server_analytics_frame::{
    answers::{Anomaly, Legacy},
    drawing::chart_card::{Card, ChartCard, SERIES_NEUTRAL, relative_delta, written_number},
    overview::{Ask, read_annotations, read_legacy_of_bot},
};
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::tiles::TagJoins,
    writing::translated_texts::{change_in, percent, text, text_with},
};

/// What `components/analytics/members.html` shows.
#[derive(Serialize)]
pub struct Members {
    card: Option<ChartCard>,
    /// The server has a tag: its card shows, empty without a count.
    has_tag: bool,
    tag: Option<TagJoins>,
    sources_description: String,
    kinds: Vec<Bar>,
    quality: Vec<Tile>,
    ages: Vec<Age>,
    links: Vec<LinkRow>,
    inviters: Vec<InviterRow>,
    compare: bool,
    roles: Vec<Bar>,
    /// Where a new count of the members is asked.
    rescans: String,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Option<Members> {
    let settings = ask.settings;
    let mut path = format!("/analytics/members/overview?{}", settings.period_query());
    if settings.include_bots {
        path.push_str("&includeBots=1");
    }
    let (answer, annotations, legacy) = tokio::join!(
        read_answer::<Answer>(async {
            members_overview::read(
                ask.visit.engine(),
                ask.visit.member.clone(),
                query_in(&path)?,
            )
            .await
        }),
        read_annotations(ask),
        read_legacy_of_bot(ask),
    );
    let answer = answer?;
    let legacy = legacy.as_ref();
    let no_anomalies: &[Anomaly] = &[];
    let card = Card {
        settings,
        tab: "members",
        metrics: metrics(&answer, legacy),
        dates: answer
            .series
            .iter()
            .map(|day| day.date_key.clone())
            .collect(),
        hourly_possible: false,
        anomalies: no_anomalies,
        annotations: &annotations,
        may_annotate: true,
        member_id: &ask.visit.member.session.user_id,
        may_delete_any: ask.may_delete_any,
        forecast_allowed: false,
        here: ask.here.clone(),
    }
    .draw(None, None);
    let has_tag = legacy.is_some_and(|legacy| legacy.clan_tag.is_some());
    Some(Members {
        card,
        has_tag,
        tag: answer.tag.as_ref().map(tag_card),
        sources_description: text_with(
            "anx_mem_sources_desc",
            &[("count", &written_number(answer.sources.tracked))],
        ),
        kinds: kinds(&answer.sources.kinds),
        quality: quality(&answer.newcomers),
        ages: ages(&answer.newcomers.account_age),
        links: answer.sources.links.iter().map(link_row).collect(),
        inviters: answer
            .inviters
            .iter()
            .enumerate()
            .map(|(index, inviter)| InviterRow {
                rank: index + 1,
                member: members.show(
                    &inviter.user_id,
                    inviter.name.as_deref(),
                    inviter.avatar_url.as_deref(),
                ),
                still_here: inviter.retention.map_or_else(String::new, still_here_text),
                joined: written_number(inviter.joined),
                change: relative_delta(inviter.joined, inviter.previous).map_or_else(
                    || text("anx_delta_new"),
                    |delta| change_in(delta, "percent", "n"),
                ),
            })
            .collect(),
        compare: settings.compare,
        roles: legacy.map(roles).unwrap_or_default(),
        rescans: format!("{}/members/rescan", ask.here),
    })
}

fn tag_card(tag: &TagAnswer) -> TagJoins {
    TagJoins {
        holders_label: text("tjc_holders"),
        holders_value: written_number(tag.holders),
        gained_label: text("tjc_gained"),
        gained_value: format!(
            "{}{}",
            if tag.gained > 0.0 { "+" } else { "" },
            written_number(tag.gained)
        ),
        unknown_label: text("tjc_unknown"),
        unknown_value: written_number(tag.unknown_joins),
        unknown_hint: text_with(
            "tjc_unknown_hint",
            &[
                ("count", &written_number(tag.unknown_joins)),
                (
                    "pct",
                    &tag.unknown_share
                        .map_or_else(|| "–".to_string(), |share| percent(share, 0)),
                ),
            ],
        ),
        days_text: text_with("tjc_days", &[("days", &tag.days_measured.to_string())]),
    }
}

/// The roles and their holders; the grey of Discord is no color.
fn roles(legacy: &Legacy) -> Vec<Bar> {
    let most = legacy
        .role_distribution
        .iter()
        .map(|role| role.count)
        .fold(1.0, f64::max);
    legacy
        .role_distribution
        .iter()
        .map(|role| Bar {
            label: role.role_name.clone(),
            value_label: written_number(role.count),
            percent: role.count / most * 100.0,
            color: role
                .color
                .as_deref()
                .filter(|color| !matches!(*color, "#000000" | "#99AAB5"))
                .unwrap_or(SERIES_NEUTRAL)
                .to_string(),
            sub: String::new(),
        })
        .collect()
}
