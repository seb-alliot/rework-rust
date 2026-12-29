//! What stands before the cases: a cell turned off or about to be, a session too old,
//! an emergency access.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use crate::saved::Status;
use tools::writing::translated_texts::{date_and_time, text_with};

/// What stands before the cases.
#[derive(Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum CasesDoor {
    /// The cell is turned off.
    Off,
    /// The member signed in too long ago.
    SignInAgain,
    /// Not of the cell, and without an emergency access.
    Closed,
    Open,
}

/// The member's emergency access, while it lasts.
#[derive(Serialize)]
pub(super) struct Emergency<'a> {
    lasts: String,
    /// To end it now.
    id: Option<&'a str>,
}

/// The cell is about to be turned off.
#[derive(Serialize)]
pub(super) struct Closing {
    title: String,
    asked_by: String,
}

pub(super) fn door_of(status: &Status, must_sign_in_again: bool) -> CasesDoor {
    if !status.enabled {
        CasesDoor::Off
    } else if must_sign_in_again {
        CasesDoor::SignInAgain
    } else if !status.has_case_access {
        CasesDoor::Closed
    } else {
        CasesDoor::Open
    }
}

pub(super) fn emergency<'a>(status: &'a Status, zone: &Tz) -> Option<Emergency<'a>> {
    status
        .break_glass_expires_at
        .filter(|_| status.enabled && !status.is_team_member)
        .map(|until| Emergency {
            lasts: text_with(
                "wb_break_glass_active_desc",
                &[(
                    "time",
                    &until.with_timezone(zone).format("%H:%M:%S").to_string(),
                )],
            ),
            id: status.break_glass_log_id.as_deref(),
        })
}

pub(super) fn closing(status: &Status, zone: &Tz) -> Option<Closing> {
    status
        .dissolution_at
        .filter(|_| status.enabled)
        .map(|date| Closing {
            title: text_with(
                "wb_dissolution_title",
                &[("date", &date_and_time(&date, zone))],
            ),
            asked_by: text_with(
                "wb_dissolution_desc",
                &[("name", status.dissolution_by_name.as_deref().unwrap_or("-"))],
            ),
        })
}
