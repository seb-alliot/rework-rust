//! A task, what it is about and how urgent it is.
use std::cmp::Reverse;

use runique::prelude::*;

use base::common::writing::format::iso_date;

/// From the most pressing to the least.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Severity {
    Critical,
    Warning,
    Info,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Subject {
    BotPermissions,
    BrokenReferences,
    TicketsPendingValidation,
    TicketsUnclaimed,
    BanAppealsPending,
    SanctionReportsMissing,
    AdminRequestsPending,
    AltDetections,
    AltLinksPending,
    AbsencesPending,
    StaffTasksMine,
    PollsUnvoted,
    MeetingsUpcoming,
    RecruitmentPending,
    SuggestionsPending,
    ChannelHealthAlerts,
    WorkflowFailures,
}

impl Subject {
    /// The module the subject belongs to, which is also its section; `None`
    /// for what only those who set the server up see.
    pub(super) fn module(self) -> Option<&'static str> {
        match self {
            Self::BotPermissions | Self::BrokenReferences | Self::AdminRequestsPending => None,
            Self::TicketsPendingValidation | Self::TicketsUnclaimed => Some("tickets"),
            Self::BanAppealsPending => Some("ban_appeals"),
            Self::SanctionReportsMissing => Some("sanctions"),
            Self::AltDetections | Self::AltLinksPending => Some("double_accounts"),
            Self::AbsencesPending | Self::StaffTasksMine => Some("absences"),
            Self::PollsUnvoted => Some("polls"),
            Self::MeetingsUpcoming => Some("meetings"),
            Self::RecruitmentPending => Some("recruitment"),
            Self::SuggestionsPending => Some("suggestions"),
            Self::ChannelHealthAlerts => Some("channel_health"),
            Self::WorkflowFailures => Some("workflows"),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct Preview {
    pub(super) id: String,
    pub(super) label: String,
    /// When it was sent, is due or starts.
    at: Option<String>,
}

impl Preview {
    pub(super) fn new(id: String, label: String, at: Option<&NaiveDateTime>) -> Self {
        Self {
            id,
            label,
            at: at.map(iso_date),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Task {
    pub(super) key: Subject,
    pub(super) severity: Severity,
    pub(super) count: i64,
    /// The part of the reader: their sanctions without a report, their tasks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) mine: Option<i64>,
    /// Since when the oldest one waits.
    pub(super) oldest_at: Option<String>,
    /// The page where to settle it.
    pub(super) href: String,
    pub(super) preview: Vec<Preview>,
}

impl Task {
    /// The severest first, then what the reader has a part in, then what
    /// waits for the longest, then the most numerous.
    pub(super) fn rank(&self) -> impl Ord + use<> {
        (
            self.severity,
            self.mine.unwrap_or(0) == 0,
            self.oldest_at.is_none(),
            self.oldest_at.clone(),
            Reverse(self.count),
        )
    }
}
