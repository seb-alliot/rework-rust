//! The signals the staff should look at.
use runique::chrono::TimeDelta;
use runique::{
    prelude::Serialize,
    translation::{t, tf},
};

use super::{Identity, moderation_record::Moderation};

/// What the staff should look at.
#[derive(Serialize)]
pub(super) struct Signal {
    key: &'static str,
    label: String,
    tone: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    count: Option<u64>,
}

/// A signal whose text tells a number.
fn counted(key: &'static str, tone: &'static str, count: u64) -> Signal {
    Signal {
        key,
        label: tf(&format!("api.member_signal_{key}"), &[count]),
        tone,
        count: Some(count),
    }
}

/// What the signals are drawn from.
pub(super) struct Seen {
    pub(super) identity: Identity,
    pub(super) moderation: Moderation,
    pub(super) joins: u64,
    pub(super) invited: usize,
    pub(super) invited_left_within_week: usize,
}

/// A warning for two of them or more within the month.
const WARNS_NOTICED: u64 = 2;

/// An account this young when it joined is told to the staff.
const VERY_YOUNG_DAYS: i64 = 7;

const YOUNG_DAYS: i64 = 30;

const JOINS_NOTICED: u64 = 3;

/// Below that many invited members, those who left say nothing.
const INVITED_NOTICED: usize = 5;

/// What deserves attention, the most serious first. Each signal reads alone:
/// the dashboard translates it from `key` and `count`, `label` is for the
/// other readers of the route.
pub(super) fn signals(seen: &Seen) -> Vec<Signal> {
    let Moderation {
        active_sanctions,
        recent_warns,
        pending_reports,
        linked_accounts,
    } = seen.moderation;
    let mut signals = Vec::new();
    if active_sanctions > 0 {
        signals.push(counted("active_sanction", "danger", active_sanctions));
    }
    if seen.identity.is_some_and(|(.., is_suspected)| is_suspected) {
        signals.push(Signal {
            key: "suspected_alt",
            label: t("api.member_signal_suspected_alt").into_owned(),
            tone: "danger",
            count: None,
        });
    }
    if pending_reports > 0 {
        signals.push(counted("reports", "warning", pending_reports));
    }
    if recent_warns >= WARNS_NOTICED {
        signals.push(counted("warns", "warning", recent_warns));
    }
    if let Some((Some(created), Some(joined), ..)) = seen.identity {
        let age = joined - created;
        if age < TimeDelta::days(VERY_YOUNG_DAYS) {
            signals.push(counted("young_account", "warning", VERY_YOUNG_DAYS as u64));
        } else if age < TimeDelta::days(YOUNG_DAYS) {
            signals.push(counted("young_account", "info", YOUNG_DAYS as u64));
        }
    }
    if linked_accounts > 0 {
        signals.push(counted("linked", "info", linked_accounts));
    }
    if seen.joins >= JOINS_NOTICED {
        signals.push(counted("rejoins", "info", seen.joins));
    }
    if seen.invited >= INVITED_NOTICED && seen.invited_left_within_week * 2 >= seen.invited {
        signals.push(Signal {
            key: "invite_churn",
            label: t("api.member_signal_invite_churn").into_owned(),
            tone: "warning",
            count: None,
        });
    }
    signals
}
