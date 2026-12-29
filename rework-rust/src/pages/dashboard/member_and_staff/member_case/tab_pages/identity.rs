//! The tab « Identité »: the profile, its dates, the boosts, the verifications, the
//! roles, and every change of their identity.
use runique::prelude::*;

use super::{
    boosts_and_checks::{Boosts, Verified},
    summary::{Roles, username},
};
use crate::member_case::{
    Case, Profile,
    rail::{Tag, server_tag},
    said::Fact,
};
use page_member_sheet::case_file::PastValue;
use tools::{
    figures::measures::CountedTab,
    people::initial_avatars::DISCORD_IMAGES,
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{number, text},
    },
};

/// What the bot follows of an identity: its name, its text and its icon.
const FOLLOWED: [(&str, &str, &str); 7] = [
    ("all", "mcm_history_all", "history"),
    ("username", "mcm_history_username", "user"),
    ("displayName", "mcm_history_displayName", "badge-check"),
    ("avatar", "mcm_history_avatar", "image"),
    ("bio", "mcm_history_bio", "align-left"),
    ("tag", "mcm_history_tag", "tag"),
    ("pronouns", "mcm_history_pronouns", "heart"),
];
const EVERYTHING: &str = "all";

#[derive(Serialize)]
pub struct IdentityTab {
    profile: Vec<Fact>,
    server_tag: Option<Tag>,
    dates: Vec<Fact>,
    boost: Option<Boosts>,
    verified: Verified,
    /// For a member of the staff.
    staff: Vec<Fact>,
    roles: Roles,
    filters: Vec<CountedTab>,
    changes: Vec<Change>,
}

#[derive(Serialize)]
struct Change {
    icon: &'static str,
    label: String,
    date: LocalDate,
    /// `avatar`, `bio`, `username` or `value`.
    kind: &'static str,
    old: Option<String>,
    new: Option<String>,
}

impl IdentityTab {
    pub fn of(case: &Case<'_>, history: Option<&str>) -> Self {
        let file = case.file;
        let wanted = FOLLOWED
            .iter()
            .map(|(name, ..)| *name)
            .find(|name| history == Some(*name))
            .unwrap_or(EVERYTHING);
        let changes = file.history.iter();
        Self {
            profile: profile_of(case),
            server_tag: server_tag(case),
            dates: dates_of(case),
            boost: file
                .boost
                .as_ref()
                .map(|boost| Boosts::of(boost, case.zone)),
            verified: Verified::of(case),
            staff: staff_of(case),
            roles: Roles::of(&file.roles, usize::MAX),
            filters: filters_of(case, wanted),
            changes: changes
                .filter(|change| wanted == EVERYTHING || change.field == wanted)
                .map(|change| Change::of(change, case.zone))
                .collect(),
        }
    }
}

fn profile_of(case: &Case<'_>) -> Vec<Fact> {
    let profile = case.profile();
    let read = |of: fn(&Profile) -> Option<&String>| profile.and_then(of).map(String::as_str);
    vec![
        Fact::new("mcm_discord_id", case.id.to_string()),
        Fact::new("mcm_username", username(case)),
        Fact::or(
            "mcm_global_name_cap",
            read(|profile| profile.global_name.as_ref()),
            "mcm_unknown",
        ),
        Fact::or(
            "mcm_server_nickname",
            read(|profile| profile.display_name.as_ref()),
            "mcm_unknown",
        ),
        Fact::or(
            "mcm_pronouns",
            read(|profile| profile.pronouns.as_ref()),
            "mcm_not_specified_plural",
        ),
        Fact::language(
            "mcm_language_locale",
            read(|profile| profile.locale.as_ref()),
        ),
    ]
}

fn dates_of(case: &Case<'_>) -> Vec<Fact> {
    let (profile, zone) = (case.profile(), case.zone);
    let moment = |label: &str, of: fn(&Profile) -> Option<&DateTime<Utc>>| {
        Fact::moment(label, profile.and_then(of), zone)
    };
    let mut dates = vec![
        moment("mcm_account_creation", |profile| {
            profile.account_created_at.as_ref()
        }),
        moment("mcm_server_join", |profile| {
            profile.guild_joined_at.as_ref()
        }),
    ];
    if let Some(left) = profile.and_then(|profile| profile.guild_left_at.as_ref()) {
        dates.push(Fact::moment("mcm_last_leave", Some(left), zone).alert());
    }
    dates.extend([
        moment("mcm_first_seen", |profile| profile.first_seen_at.as_ref()),
        moment("mcm_last_seen", |profile| profile.last_seen_at.as_ref()),
    ]);
    dates
}

/// Nothing for who isn't of the staff.
fn staff_of(case: &Case<'_>) -> Vec<Fact> {
    let Some(profile) = case.profile() else {
        return Vec::new();
    };
    let grade = profile.staff_grade.as_ref();
    let Some(grade) = grade.filter(|grade| !grade.is_empty()) else {
        return Vec::new();
    };
    let tutor = if profile.is_tutor {
        "mcm_tutor_yes"
    } else {
        "mcm_tutor_no"
    };
    vec![
        Fact::new("mcm_current_grade", grade.clone()),
        Fact::new("mcm_tutor_status", text(tutor)),
    ]
}

/// What the history can be cut down to, `wanted` being shown.
fn filters_of(case: &Case<'_>, wanted: &str) -> Vec<CountedTab> {
    let here = case.tab("identite");
    let filter = |(name, label, icon): &(&'static str, &str, &'static str)| {
        let changes = case.file.history.iter();
        let count = changes
            .filter(|change| *name == EVERYTHING || change.field == *name)
            .count();
        CountedTab {
            label: text(label),
            icon,
            href: if *name == EVERYTHING {
                format!("{here}#identity-history")
            } else {
                format!("{here}?history={name}#identity-history")
            },
            active: *name == wanted,
            count: (count > 0).then(|| number(count as i64)),
        }
    };
    FOLLOWED.iter().map(filter).collect()
}

impl Change {
    fn of(change: &PastValue, zone: &runique::chrono_tz::Tz) -> Self {
        let known = FOLLOWED.iter().find(|(name, ..)| *name == change.field);
        let is_avatar = change.field == "avatar";
        let value = |value: &Option<String>| {
            let value = value.as_ref().filter(|value| {
                !value.is_empty() && (!is_avatar || value.starts_with(DISCORD_IMAGES))
            });
            value.cloned()
        };
        Self {
            icon: known.map_or("pen", |(.., icon)| *icon),
            label: known.map_or_else(|| change.field.clone(), |(_, label, _)| text(label)),
            date: LocalDate::or(
                change.recorded_at.as_ref(),
                Written::Precise,
                zone,
                "mcm_unknown",
            ),
            kind: match change.field.as_str() {
                "avatar" => "avatar",
                "bio" => "bio",
                "username" => "username",
                _ => "value",
            },
            old: value(&change.old_value),
            new: value(&change.new_value),
        }
    }
}
