//! What waits for the staff: the reports of members, the invites asked, and
//! the lineage of a member's invites (`?user=` of the address).
use runique::prelude::*;

use crate::pages::dashboard::shared::{
    discord_text::{Piece, pieces},
    form_choices::{Choice, channel_name},
    translated_texts::{ago, date_and_time, text, text_with},
};

/// `/raid-protection/reports?status=PENDING`.
#[derive(Deserialize)]
pub struct Reports {
    pub reports: Vec<Report>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    id: String,
    reporter_id: String,
    target_id: String,
    reason: String,
    channel_id: Option<String>,
    message_content: Option<String>,
    created_at: DateTime<Utc>,
}

/// `/raid-protection/invite-requests`.
#[derive(Deserialize)]
pub struct InviteRequests {
    pub requests: Vec<InviteRequest>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteRequest {
    id: String,
    creator_id: String,
    channel_id: String,
    max_uses: i64,
    max_age_sec: i64,
    pub status: String,
    created_at: DateTime<Utc>,
}

/// `/raid-protection/lineage/{userId}`.
#[derive(Deserialize)]
pub struct LineageAnswer {
    report: Option<LineageReport>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LineageReport {
    user_id: String,
    chain: Vec<String>,
    trust: Trust,
    direct_invites: i64,
    total_descendants: i64,
    tainted_descendants: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trust {
    penalty: i64,
    tainted_by: Option<String>,
    depth: i64,
}

#[derive(Serialize)]
pub struct Queues {
    reports: Vec<ReportCard>,
    requests: Vec<RequestCard>,
    /// The member asked, as written in the address.
    user: String,
    lineage: Option<Lineage>,
    /// The member asked isn't known to the bot.
    lineage_failed: bool,
}

#[derive(Serialize)]
struct ReportCard {
    id: String,
    reporter: String,
    target: String,
    when: String,
    reason: String,
    message: Vec<Piece>,
    channel: String,
}

#[derive(Serialize)]
struct RequestCard {
    id: String,
    creator: String,
    channel: String,
    details: String,
}

#[derive(Serialize)]
struct Lineage {
    user_id: String,
    tiles: Vec<Tile>,
    penalty: String,
    sponsor: String,
    tainted_by: String,
    ancestors: Vec<String>,
    has_descendants: bool,
    /// `None` until the quarantine is simulated.
    simulated: Option<Simulated>,
}

/// What the quarantine would touch, and what to ask before applying it.
#[derive(Serialize)]
struct Simulated {
    preview: String,
    confirm: String,
    is_empty: bool,
}

#[derive(Serialize)]
struct Tile {
    value: i64,
    label: String,
    is_alarming: bool,
}

impl Queues {
    pub fn of(
        reports: Vec<Report>,
        requests: Vec<InviteRequest>,
        user: String,
        lineage: Option<LineageAnswer>,
        touched: Option<usize>,
        channels: &[Choice],
    ) -> Self {
        let lineage = lineage
            .and_then(|answer| answer.report)
            .map(|report| Lineage::of(report, touched));
        Self {
            reports: reports
                .into_iter()
                .map(|report| ReportCard {
                    when: ago(&report.created_at),
                    message: report
                        .message_content
                        .as_deref()
                        .map(pieces)
                        .unwrap_or_default(),
                    channel: report
                        .channel_id
                        .map(|id| {
                            text_with(
                                "arx_in_channel",
                                &[("channel", &channel_name(&id, channels))],
                            )
                        })
                        .unwrap_or_default(),
                    id: report.id,
                    reporter: report.reporter_id,
                    target: report.target_id,
                    reason: report.reason,
                })
                .collect(),
            requests: requests
                .into_iter()
                .filter(|request| request.status == "PENDING")
                .map(|request| {
                    let uses = if request.max_uses == 0 {
                        text("arx_uses_unlimited")
                    } else {
                        text_with(
                            "arx_uses_count",
                            &[("count", &request.max_uses.to_string())],
                        )
                    };
                    let expiry = if request.max_age_sec == 0 {
                        text("arx_no_expiry")
                    } else {
                        let hours = (request.max_age_sec as f64 / 3600.0).round() as i64;
                        text_with("arx_hours", &[("count", &hours.to_string())])
                    };
                    RequestCard {
                        channel: text_with(
                            "arx_for_channel",
                            &[("channel", &channel_name(&request.channel_id, channels))],
                        ),
                        details: format!("{uses} · {expiry} · {}", ago(&request.created_at)),
                        id: request.id,
                        creator: request.creator_id,
                    }
                })
                .collect(),
            lineage_failed: !user.is_empty() && lineage.is_none(),
            user,
            lineage,
        }
    }

    /// For the count of the tab.
    pub fn waiting(&self) -> usize {
        self.reports.len() + self.requests.len()
    }
}

impl Lineage {
    fn of(report: LineageReport, touched: Option<usize>) -> Self {
        let tile = |value: i64, label: &str| Tile {
            value,
            label: text(label),
            is_alarming: false,
        };
        Self {
            tiles: vec![
                tile(report.chain.len() as i64, "arx_lineage_levels"),
                tile(report.direct_invites, "arx_lineage_direct"),
                tile(report.total_descendants, "arx_lineage_total"),
                Tile {
                    is_alarming: report.tainted_descendants > 0,
                    ..tile(report.tainted_descendants, "arx_lineage_tainted")
                },
            ],
            penalty: if report.trust.penalty > 0 {
                format!("−{}", report.trust.penalty)
            } else {
                String::new()
            },
            sponsor: text_with(
                "arx_penalty_sponsor",
                &[("depth", &report.trust.depth.to_string())],
            ),
            tainted_by: report.trust.tainted_by.unwrap_or_default(),
            ancestors: report.chain.into_iter().rev().collect(),
            has_descendants: report.total_descendants > 0,
            user_id: report.user_id,
            simulated: touched.map(Simulated::of),
        }
    }
}

impl Simulated {
    fn of(touched: usize) -> Self {
        let count = touched.to_string();
        let counted = |name: &str| text_with(name, &[("count", &count)]);
        Self {
            preview: counted("arx_quarantine_preview"),
            confirm: format!(
                "{}\n\n{}",
                counted("arx_quarantine_confirm_title"),
                text("arx_quarantine_confirm_desc")
            ),
            is_empty: touched == 0,
        }
    }
}

/// `/raid-protection/jail/members`.
#[derive(Deserialize)]
pub struct Jails {
    pub jails: Vec<Jail>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Jail {
    pub user_id: String,
    source: String,
    reason: Option<String>,
    release_at: Option<DateTime<Utc>>,
}

/// Why a member is in the jail.
const JAIL_SOURCES: &[(&str, &str)] = &[
    ("MANUAL", "arx_jail_src_manual"),
    ("SERVER_TAG", "arx_jail_src_server_tag"),
    ("ACCOUNT_AGE", "arx_jail_src_account_age"),
    ("DISCORD_QUARANTINE", "arx_jail_src_discord"),
    ("HONEYPOT", "Honeypot"),
    ("VISION", "sec_tab_antiraid_vision"),
];

#[derive(Serialize)]
pub struct Jailed {
    name: String,
    why: String,
    until: String,
}

impl Jailed {
    /// `name`: the member's, or their id.
    pub fn of(jail: Jail, name: String, zone: &chrono_tz::Tz) -> Self {
        let source = JAIL_SOURCES
            .iter()
            .find(|(source, _)| *source == jail.source)
            .map_or_else(
                || jail.source.clone(),
                |(_, label)| {
                    if label.contains('_') {
                        text(label)
                    } else {
                        sea_orm::Iden::to_string(label)
                    }
                },
            );
        Self {
            name,
            why: match jail.reason {
                Some(reason) if !reason.is_empty() => format!("{source} · {reason}"),
                _ => source,
            },
            until: jail.release_at.map_or_else(
                || text("arx_jail_permanent"),
                |date| text_with("arx_jail_until", &[("date", &date_and_time(&date, zone))]),
            ),
        }
    }
}
