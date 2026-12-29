//! How the messages about an appeal name sanctions, verdicts and states.
use runique::translation::Lang;

use crate::bot_texts::said;
use entities_sanctions::{
    ban_appeal::BanAppealStatus,
    ban_appeal_sanction::{AppealItemOutcome, Model as Contested},
};

pub fn kind_label(kind: &str, lang: Lang) -> String {
    let key = match kind {
        "WARN" => "y6_appeal_type_warn",
        "KICK" => "y6_appeal_type_kick",
        "TIMEOUT" => "y6_appeal_type_timeout",
        "TEMP_BAN" => "y6_appeal_type_temp_ban",
        "BAN" => "y6_appeal_type_ban",
        "JAIL" => "y6_appeal_type_jail",
        _ => return "Softban".to_string(),
    };
    said(lang, key, &[])
}

pub(super) struct Outcome {
    pub emoji: &'static str,
    label: &'static str,
}

impl Outcome {
    pub fn of(outcome: &AppealItemOutcome) -> Self {
        let (emoji, label) = match outcome {
            AppealItemOutcome::Pending => ("⏳", "y6_appeal_outcome_pending"),
            AppealItemOutcome::Upheld => ("⚖️", "y6_appeal_outcome_upheld"),
            AppealItemOutcome::Archived => ("📦", "y6_appeal_outcome_archived"),
            AppealItemOutcome::Deleted => ("🗑️", "y6_appeal_outcome_deleted"),
            AppealItemOutcome::Locked => ("🔒", "y6_appeal_outcome_locked"),
        };
        Self { emoji, label }
    }

    pub fn label(&self, lang: Lang) -> String {
        said(lang, self.label, &[])
    }
}

/// The verdict on each sanction, a line each.
pub(super) fn verdicts(items: &[Contested], lang: Lang) -> String {
    let lines = items.iter().map(|item| {
        let outcome = Outcome::of(&item.outcome);
        let kind = kind_label(item.sanction_type.db_value(), lang);
        format!("{} {kind} - {}", outcome.emoji, outcome.label(lang))
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// The emoji, the color and the name of a state.
pub(super) fn state(status: &BanAppealStatus, lang: Lang) -> (&'static str, u32, String) {
    let (emoji, color, key) = match status {
        BanAppealStatus::Pending => ("⏳", 0xf5_9e_0b, "y6_appeal_status_pending"),
        BanAppealStatus::NeedsInfo => ("💬", 0x3b_82_f6, "y6_appeal_status_needs_info"),
        BanAppealStatus::Accepted => ("✅", 0x22_c5_5e, "y6_appeal_status_accepted"),
        BanAppealStatus::Denied => ("❌", 0xef_44_44, "y6_appeal_status_denied"),
        BanAppealStatus::DeniedPermanent => ("⛔", 0x7f_1d_1d, "y6_appeal_status_denied_permanent"),
    };
    (emoji, color, said(lang, key, &[]))
}
