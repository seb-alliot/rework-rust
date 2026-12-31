//! How a sanction is named to the staff.
// Bot: sanction.ts, `sanctionTypeLabel` and those beside it.
use runique::translation::Lang;

use entities_sanctions::sanction::SanctionStatus;
use guild_moderation::{applied_sanctions::warnings::REMINDER, bot_texts::said};

const WARN: &str = "WARN";

/// `kind` as the database writes it: the tables of repetitions have a type of their own.
pub fn kind(kind: &str, lang: Lang) -> String {
    let key = match kind {
        WARN => "b1_sanction_label_warn",
        "TIMEOUT" => "b1_sanction_label_timeout",
        "KICK" => "b1_sanction_label_kick",
        "TEMP_BAN" => "b1_sanction_label_tempban",
        "BAN" => "b1_sanction_label_ban",
        "SOFTBAN" => "b1_sanction_label_softban",
        "JAIL" => "y5_sanctionService_type_jail",
        _ => return kind.to_string(),
    };
    said(lang, key, &[])
}

/// The same, a warning that weighs nothing being a reminder.
pub fn kind_or_reminder(named: &str, weight: i32, lang: Lang) -> String {
    if named == WARN && weight == REMINDER {
        gravity(weight, lang)
    } else {
        kind(named, lang)
    }
}

/// The sanction of a tier: a warning says how serious it is.
pub fn tier(named: &str, weight: i32, lang: Lang) -> String {
    if named == WARN && weight != REMINDER {
        format!("{} ({})", kind(named, lang), gravity(weight, lang))
    } else {
        kind_or_reminder(named, weight, lang)
    }
}

pub fn gravity(weight: i32, lang: Lang) -> String {
    let key = match weight {
        REMINDER => "b1_gravity_reminder",
        3 => "b1_gravity_high",
        2 => "b1_gravity_normal",
        _ => "b1_gravity_low",
    };
    said(lang, key, &[])
}

pub fn emoji(kind: &str) -> &'static str {
    match kind {
        WARN => "⚠️",
        "TIMEOUT" => "⏳",
        "KICK" => "👢",
        "TEMP_BAN" => "🚫",
        "BAN" => "⛔",
        "SOFTBAN" => "🧼",
        _ => "📌",
    }
}

pub fn status(status: &SanctionStatus, lang: Lang) -> String {
    let key = match status {
        SanctionStatus::Active => "b1_sanction_status_active",
        SanctionStatus::Resolved => "b1_sanction_status_resolved",
        SanctionStatus::Failed => "b1_sanction_status_failed",
    };
    said(lang, key, &[])
}
