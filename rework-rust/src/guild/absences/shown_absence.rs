//! An absence as the channels show it.
use runique::chrono_tz::Tz;
use runique::translation::Lang;

use super::{announcement::Declared, shown_name};
use base_database::db::now;
use base_discord::requests::messages::Embed;
use base_scheduling::written_dates;
use base_writing::format::iso_date;
use entities_team::staff_absence as absence;

/// The message of the channels.
pub(super) fn embed(declared: &Declared<'_>, lang: Lang) -> Embed {
    let said = |key: &str| lang.get(&format!("bot.y6_staff_{key}")).into_owned();
    let absence = declared.absence;
    let written = |moment| written_dates::full(moment, Tz::UTC, lang.code());
    let end = absence.end_date.map_or_else(|| said("indefinite"), written);
    let mention = |user_id: &str| format!("<@{user_id}>");
    let or = |text: &str, other: &str| {
        if text.is_empty() {
            said(other)
        } else {
            text.to_string()
        }
    };
    let description = [
        said("relay_staff").replace("{user}", &mention(&declared.away.user_id)),
        said("relay_superior").replace("{user}", &mention(declared.superior_id)),
        said("relay_type").replace("{type}", &or(&absence.kind, "absence_word")),
    ];
    Embed {
        title: said("relay_title"),
        description: Some(description.join("\n")),
        color: 0x5865F2,
        fields: vec![
            (
                said("field_display_name"),
                shown_name(declared.away).to_string(),
                true,
            ),
            (said("field_duration"), length_of(absence, lang), true),
            (
                said("field_period"),
                format!("{}\n→ {end}", written(absence.start_date)),
                false,
            ),
            (
                said("field_reason"),
                or(&absence.reason, "no_reason"),
                false,
            ),
            (
                said("field_message"),
                or(absence.message.as_deref().unwrap_or_default(), "none"),
                false,
            ),
            (
                said("field_superior"),
                declared
                    .superior
                    .map_or(declared.superior_id, shown_name)
                    .to_string(),
                true,
            ),
            (said("field_reference"), absence.id.clone(), true),
        ],
        footer: Some(said("relay_footer")),
        timestamp: iso_date(&now()),
        ..Default::default()
    }
}

/// How long the absence lasts: `45 min`, `3.5 h`, `2 j 4 h`.
pub(super) fn length_of(absence: &absence::Model, lang: Lang) -> String {
    let Some(end) = absence.end_date else {
        return lang.get("bot.y6_staff_indefinite").into_owned();
    };
    // At most one digit after the point, none for a whole number.
    let hours_in = |minutes: f64| (minutes / 6.0).round() / 10.0;
    let minutes = (end - absence.start_date).num_seconds().max(0) as f64 / 60.0;
    if minutes < 60.0 {
        return format!("{} min", minutes.round().max(1.0));
    }
    const DAY: f64 = 24.0 * 60.0;
    if minutes < DAY {
        return format!("{} h", hours_in(minutes));
    }
    let days = (minutes / DAY).floor();
    let unit = lang.get("bot.y6_staff_day_unit");
    let left = hours_in(minutes - days * DAY);
    if left <= 0.0 {
        format!("{days} {unit}")
    } else {
        format!("{days} {unit} {left} h")
    }
}
