//! How long a member boosted the server, and how they were verified.
use runique::prelude::*;

use crate::member_case::{Case, said::Fact};
use page_member_sheet::case_file::Boost;
use tools::writing::{
    local_dates::{DatedText, LocalDate, Written},
    translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub(super) struct Boosts {
    facts: Vec<Fact>,
    periods: Vec<BoostedFor>,
}

#[derive(Serialize)]
struct BoostedFor {
    start: LocalDate,
    end: LocalDate,
    days: String,
}

#[derive(Serialize)]
pub(super) struct Verified {
    count: String,
    facts: Vec<Fact>,
    asked: Vec<AskedOnce>,
}

#[derive(Serialize)]
struct AskedOnce {
    asked: DatedText,
    verified: Option<DatedText>,
    status: String,
    tone: &'static str,
}

impl Boosts {
    pub(super) fn of(boost: &Boost, zone: &runique::chrono_tz::Tz) -> Self {
        let periods = boost.periods.iter().map(|period| BoostedFor {
            start: LocalDate::of(&period.start, Written::Precise, zone),
            end: LocalDate::or(
                period.end.as_ref(),
                Written::Precise,
                zone,
                "mcm_boost_ongoing",
            ),
            days: days(period.days),
        });
        Self {
            facts: vec![
                match &boost.boosting_since {
                    Some(date) => Fact::moment("mcm_boost_since", Some(date), zone),
                    None => Fact::new("mcm_boost_since", text("mcm_boost_not")),
                },
                Fact::new("mcm_boost_total", days(boost.total_days)),
                Fact::new("mcm_boost_periods", boost.period_count.to_string()),
            ],
            periods: periods.collect(),
        }
    }
}

fn days(count: i64) -> String {
    text_with("boost_days", &[("count", &count.to_string())])
}

impl Verified {
    pub(super) fn of(case: &Case<'_>) -> Self {
        let known = &case.file.verifications;
        let written = |date: Option<&DateTime<Utc>>| {
            LocalDate::or(date, Written::DayAndTime, case.zone, "mcm_verif_never")
        };
        Self {
            count: text_with(
                "mcm_verif_history_count",
                &[("count", &known.total.to_string())],
            ),
            facts: vec![
                Fact::dated(
                    "mcm_verif_last_request",
                    written(known.last_requested_at.as_ref()),
                ),
                Fact::dated(
                    "mcm_verif_last_verified",
                    written(known.last_verified_at.as_ref()),
                ),
            ],
            asked: known
                .entries
                .iter()
                .map(|entry| {
                    let (tone, status) = match entry.status.as_str() {
                        "VERIFIED" => ("success", "mcm_verif_status_verified"),
                        "PENDING" => ("warning", "mcm_verif_status_pending"),
                        "FLAGGED" => ("danger", "mcm_verif_status_flagged"),
                        _ => ("neutral", "mcm_verif_status_expired"),
                    };
                    AskedOnce {
                        asked: DatedText::of(
                            "mcm_verif_requested_on",
                            written(entry.requested_at.as_ref()),
                        ),
                        verified: entry.verified_at.as_ref().map(|date| {
                            DatedText::of("mcm_verif_verified_on", written(Some(date)))
                        }),
                        status: text(status),
                        tone,
                    }
                })
                .collect(),
        }
    }
}
