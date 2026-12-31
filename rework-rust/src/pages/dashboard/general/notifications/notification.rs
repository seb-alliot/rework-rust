//! A notification as the inbox shows it.
use runique::{
    chrono_tz::Tz,
    prelude::{serde_json::Value, *},
};

use super::filters::GuildNames;
use base_writing::format::iso_date;
use entities_settings::notification::Model;
use member_notifications::is_category;
use tools::{
    page::{icon_names::category_icon, page_links::link_to},
    writing::{
        plain_messages::plain_message,
        translated_texts::{ago, number, text, text_with},
    },
};

#[derive(Serialize)]
pub(super) struct Notification {
    pub(super) id: String,
    title: String,
    message: String,
    icon: &'static str,
    tone: &'static str,
    family: String,
    family_icon: &'static str,
    pub(super) guild: String,
    date: String,
    age: String,
    is_read: bool,
    is_archived: bool,
    /// How many it stands for, when several were grouped.
    grouped: Option<String>,
    href: Option<String>,
    asks_decision: bool,
}

/// A request to accept or refuse from the inbox, on the server of the notification.
pub(super) struct Decision {
    pub(super) guild_id: String,
    /// That of the request.
    pub(super) id: String,
    pub(super) about: AskedFor,
}

pub(super) enum AskedFor {
    Absence,
    Resignation,
}

impl Notification {
    pub(super) fn of(entry: Model, names: &GuildNames, zone: &Tz) -> Self {
        let (icon, tone) = severity_look(&entry.notification_type);
        let category = if is_category(&entry.category) {
            entry.category.as_str()
        } else {
            "system"
        };
        Self {
            icon,
            tone,
            family: text(&format!("ntf_cat_{category}")),
            family_icon: category_icon(category),
            guild: names.name(&entry.guild_id),
            date: iso_date(&entry.updated_at),
            age: ago(&entry.updated_at.and_utc()),
            is_read: entry.is_read,
            is_archived: entry.archived_at.is_some(),
            grouped: (entry.count > 1)
                .then(|| text_with("ntf_grouped", &[("count", &number(entry.count.into()))])),
            href: entry
                .link
                .as_deref()
                .and_then(|link| safe_link(&entry.guild_id, link)),
            asks_decision: Decision::asked_by(&entry).is_some(),
            id: entry.id,
            title: plain_message(&entry.title, zone),
            message: plain_message(&entry.message, zone),
        }
    }
}

impl Decision {
    /// The absence or resignation the notification asks about, unless it is
    /// put away.
    pub(super) fn asked_by(entry: &Model) -> Option<Self> {
        if entry.archived_at.is_some() {
            return None;
        }
        let (key, about) = match entry.kind.as_str() {
            "planning.absence_pending" | "planning.absence_requested" => {
                ("absenceId", AskedFor::Absence)
            }
            "staff.resignation_requested" => ("resignationId", AskedFor::Resignation),
            _ => return None,
        };
        let id = entry.data.as_ref()?.get(key).and_then(Value::as_str)?;
        // It becomes a part of an address, in the journal of the administrators.
        let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        (!id.is_empty() && id.chars().all(is_plain)).then(|| Self {
            guild_id: entry.guild_id.clone(),
            id: id.to_string(),
            about,
        })
    }
}

/// The page a notification opens, on its own server. A link that is neither a
/// page of the dashboard nor `https` (`javascript:`…) isn't shown.
pub(super) fn safe_link(guild_id: &str, link: &str) -> Option<String> {
    if link.starts_with('/') && !link.starts_with("//") && !link.contains('\\') {
        return Some(link_to(guild_id, link));
    }
    link.starts_with("https://").then(|| link.to_string())
}

/// The icon and tone of a severity.
fn severity_look(severity: &str) -> (&'static str, &'static str) {
    match severity {
        "SUCCESS" => ("check-circle", "success"),
        "WARNING" => ("alert-triangle", "warning"),
        "ERROR" => ("alert-circle", "danger"),
        "CRITICAL" => ("alert-octagon", "danger"),
        _ => ("info", "primary"),
    }
}
