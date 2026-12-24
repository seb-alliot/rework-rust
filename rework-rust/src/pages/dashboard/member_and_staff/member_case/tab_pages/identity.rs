//! The tab « Identité »: the profile, its dates, the boosts, the verifications, the
//! roles, and every change of their identity.
use runique::prelude::*;

use super::summary::{Roles, username};
use crate::member_case::{
    Case,
    rail::{Tag, server_tag},
    said::Fact,
};
use pages_core::dashboard::shared::{
    figures::measures::CountedTab,
    people::initial_avatars::DISCORD_IMAGES,
    writing::{
        local_dates::{DatedText, LocalDate, Written},
        translated_texts::{number, text, text_with},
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
struct Boosts {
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
struct Verified {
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
        let (file, zone) = (case.file, case.zone);
        let profile = case.profile();
        let read = |of: fn(&crate::member_case::Profile) -> Option<&String>| {
            profile.and_then(of).map(String::as_str)
        };
        let moment =
            |label: &str, of: fn(&crate::member_case::Profile) -> Option<&DateTime<Utc>>| {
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
        let wanted = FOLLOWED
            .iter()
            .map(|(name, ..)| *name)
            .find(|name| history == Some(*name))
            .unwrap_or(EVERYTHING);
        let grade = read(|profile| profile.staff_grade.as_ref()).filter(|grade| !grade.is_empty());
        let here = case.tab("identite");
        Self {
            profile: vec![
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
            ],
            server_tag: server_tag(case),
            dates,
            boost: file.boost.as_ref().map(|boost| Boosts {
                facts: vec![
                    match &boost.boosting_since {
                        Some(date) => Fact::moment("mcm_boost_since", Some(date), zone),
                        None => Fact::new("mcm_boost_since", text("mcm_boost_not")),
                    },
                    Fact::new("mcm_boost_total", days(boost.total_days)),
                    Fact::new("mcm_boost_periods", boost.period_count.to_string()),
                ],
                periods: boost
                    .periods
                    .iter()
                    .map(|period| BoostedFor {
                        start: LocalDate::of(&period.start, Written::Precise, zone),
                        end: LocalDate::or(
                            period.end.as_ref(),
                            Written::Precise,
                            zone,
                            "mcm_boost_ongoing",
                        ),
                        days: days(period.days),
                    })
                    .collect(),
            }),
            verified: Verified::of(case),
            staff: grade.map_or_else(Vec::new, |grade| {
                let is_tutor = profile.is_some_and(|profile| profile.is_tutor);
                vec![
                    Fact::new("mcm_current_grade", grade.to_string()),
                    Fact::new(
                        "mcm_tutor_status",
                        text(if is_tutor {
                            "mcm_tutor_yes"
                        } else {
                            "mcm_tutor_no"
                        }),
                    ),
                ]
            }),
            roles: Roles::of(&file.roles, usize::MAX),
            filters: FOLLOWED
                .iter()
                .map(|(name, label, icon)| {
                    let changes = file.history.iter();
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
                })
                .collect(),
            changes: file
                .history
                .iter()
                .filter(|change| wanted == EVERYTHING || change.field == wanted)
                .map(|change| {
                    let known = FOLLOWED.iter().find(|(name, ..)| *name == change.field);
                    let is_avatar = change.field == "avatar";
                    let value = |value: &Option<String>| {
                        value.clone().filter(|value| {
                            !value.is_empty() && (!is_avatar || value.starts_with(DISCORD_IMAGES))
                        })
                    };
                    Change {
                        icon: known.map_or("pen", |(.., icon)| *icon),
                        label: known
                            .map_or_else(|| change.field.clone(), |(_, label, _)| text(label)),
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
                })
                .collect(),
        }
    }
}

fn days(count: i64) -> String {
    text_with("boost_days", &[("count", &count.to_string())])
}

impl Verified {
    fn of(case: &Case<'_>) -> Self {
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
