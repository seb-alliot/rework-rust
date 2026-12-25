//! What changed on the member: Discord's audit log, and the names, picture
//! and description they had.
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};

use super::{Actor, CHANGES, Event, Page, shortened, shortened_to};
use entities_measures::{audit_event as change, member_profile_history as identity};

const MEMBER: &str = "MEMBER";

/// The longest description shown when the member rewrote theirs.
const LONGEST_BIO: usize = 150;

pub async fn discord_changes(db: &ADb, page: Page<'_>) -> Result<Vec<Event>, DbErr> {
    type Change = (
        String,
        String,
        Option<Vec<String>>,
        Option<String>,
        Option<String>,
        Option<String>,
        NaiveDateTime,
    );
    // The values before and after stay in the database: the sheet names the fields.
    let changes: Vec<Change> = change::Entity::find()
        .select_only()
        .columns([
            change::Column::Id,
            change::Column::EventType,
            change::Column::ChangedFields,
            change::Column::ExecutorId,
            change::Column::ExecutorName,
            change::Column::Reason,
            change::Column::CreatedAt,
        ])
        .filter(change::Column::GuildId.eq(page.servers.own))
        .filter(change::Column::TargetType.eq(MEMBER))
        .filter(change::Column::TargetId.eq(page.user_id))
        .filter(change::Column::CreatedAt.lt(page.before))
        .order_by_desc(change::Column::CreatedAt)
        .limit(page.size)
        .into_tuple()
        .all(db)
        .await?;
    let events = changes.into_iter().map(
        |(id, kind, fields, executor_id, executor_name, reason, changed_at)| {
            let kind = kind.to_lowercase();
            Event::new(
                CHANGES,
                &format!("audit.{kind}"),
                format!("audit:{id}"),
                changed_at,
                change_title(&kind, fields.as_deref().unwrap_or_default()),
            )
            .described(shortened(reason.as_deref()))
            .by(Actor::if_any(
                executor_id.filter(|id| !id.is_empty()),
                executor_name,
            ))
            .linked("/activity".to_string())
        },
    );
    Ok(events.collect())
}

/// The fields that changed, by their name for a reader; the kind of event when
/// none of them has one.
fn change_title(kind: &str, fields: &[String]) -> String {
    let mut names: Vec<&str> = Vec::new();
    for field in fields {
        let name = match field.as_str() {
            "nick" | "nickname" => "api.member_field_nickname",
            "roles" => "api.member_field_roles",
            "avatar" => "api.member_field_avatar",
            "communication_disabled_until" | "communicationDisabledUntil" => {
                "api.member_field_timeout"
            }
            "deaf" => "api.member_field_deaf",
            "mute" => "api.member_field_mute",
            _ => continue,
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    if names.is_empty() {
        return tf("api.member_event_discord", &[kind.replace('_', " ")]);
    }
    let names: Vec<_> = names.into_iter().map(t).collect();
    tf("api.member_event_changed", &[names.join(", ")])
}

pub async fn identity(db: &ADb, page: Page<'_>) -> Result<Vec<Event>, DbErr> {
    let changes = identity::Entity::find()
        .filter(identity::Column::GuildId.eq(page.servers.data))
        .filter(identity::Column::UserId.eq(page.user_id))
        .filter(identity::Column::RecordedAt.lt(page.before))
        .order_by_desc(identity::Column::RecordedAt)
        .limit(page.size)
        .all(db)
        .await?;
    let events = changes.into_iter().map(|change| {
        let old = change.old_value.as_deref().filter(|old| !old.is_empty());
        let new = change.new_value.as_deref();
        let (title, description) = match change.field.as_str() {
            "username" => (
                "api.member_event_identity_username",
                replaced(old, new, "@"),
            ),
            "displayName" => (
                "api.member_event_identity_display_name",
                replaced(old, new, ""),
            ),
            "avatar" => ("api.member_event_identity_avatar", None),
            "bio" => (
                "api.member_event_identity_bio",
                shortened_to(new, LONGEST_BIO),
            ),
            "tag" => ("api.member_event_identity_tag", replaced(old, new, "")),
            "pronouns" => ("api.member_event_identity_pronouns", replaced(old, new, "")),
            _ => ("api.member_event_identity", None),
        };
        Event::new(
            CHANGES,
            &format!("member.identity.{}", change.field),
            format!("identity:{}", change.id),
            change.recorded_at,
            t(title).into_owned(),
        )
        .described(description)
        .toned("info")
    });
    Ok(events.collect())
}

/// `old → new`, each value after `mark`; the value there is when one of them
/// is missing, as for a tag the member just removed.
fn replaced(old: Option<&str>, new: Option<&str>, mark: &str) -> Option<String> {
    match (old, new) {
        (Some(old), Some(new)) => Some(format!("{mark}{old} → {mark}{new}")),
        (Some(only), None) | (None, Some(only)) => Some(format!("{mark}{only}")),
        (None, None) => None,
    }
}
