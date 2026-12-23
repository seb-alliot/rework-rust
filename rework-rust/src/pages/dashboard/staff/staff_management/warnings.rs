//! The warnings of the staff, those near the threshold first: it is where a
//! decision is made.
use std::collections::{BTreeSet, HashMap};

use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Asked, Staff, Tab, address,
    answer::{Config, Member},
    dates::{from_now, precisely},
    meter::Meter,
};
use crate::guild::staff;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    form_choices::Choice,
    member_visit::Visit,
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{number, text, text_with},
};

/// Those named by the notice of the threshold.
const MOST_NEAR: usize = 4;
const IN_FORCE: &str = "active";
const EXPIRED: &str = "expired";
const ALL: &str = "all";

/// `/staff/warnings`, the newest first.
#[derive(Deserialize)]
struct Answer {
    warnings: Vec<Warning>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    id: String,
    pub staff_user_id: String,
    staff_display_name: Option<String>,
    staff_avatar_url: Option<String>,
    pub reason: String,
    issued_by_tag: Option<String>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    expires_at: Option<DateTime<Utc>>,
}

/// As `components/staff/warnings.html` takes it.
#[derive(Serialize)]
pub struct Warnings {
    near: Option<Near>,
    query: String,
    filter: &'static str,
    filters: Vec<Filter>,
    address: String,
    /// Whether the member deletes them.
    deletes: bool,
    /// `None` when the bot doesn't answer, or keeps them from the member.
    rows: Option<Vec<Row>>,
    /// Nothing was ever written, whatever is asked.
    is_empty: bool,
    /// What to say when nothing matches, and the way to all of them.
    no_match: String,
    everything: String,
}

/// As `components/actions/filters.html` takes it.
#[derive(Serialize)]
pub struct Filter {
    pub label: String,
    pub href: String,
    pub count: String,
    pub active: bool,
}

#[derive(Serialize)]
struct Near {
    title: String,
    text: String,
    members: Vec<Close>,
}

#[derive(Serialize)]
struct Close {
    member: ShownMember,
    meter: Meter,
}

#[derive(Serialize)]
struct Row {
    id: String,
    member: ShownMember,
    grade: String,
    reason: String,
    by: Option<String>,
    date: String,
    ago: String,
    expires: Option<String>,
    is_active: bool,
}

impl Warnings {
    pub async fn load(
        visit: &Visit,
        staff: &Staff,
        files: &MemberFiles<'_>,
        zone: &Tz,
        asked: &Asked,
    ) -> Self {
        let id = visit.guild_id();
        let warnings = Warning::ask_all(visit).await;
        let query = asked.q.as_deref().unwrap_or_default().trim().to_string();
        let filter = [EXPIRED, ALL]
            .into_iter()
            .find(|each| asked.filter.as_deref() == Some(each))
            .unwrap_or(IN_FORCE);
        let count = |filter: &str| {
            let all = warnings.iter().flatten();
            all.filter(|warning| warning.is_in(filter)).count()
        };
        let filters = [
            (IN_FORCE, "sx_filter_in_force"),
            (EXPIRED, "sx_filter_expired"),
            (ALL, "common_all"),
        ]
        .into_iter()
        .map(|(each, label)| Filter {
            label: text(label),
            href: address(id, Tab::Warnings, &[("filter", each), ("q", &query)]),
            count: number(count(each) as i64),
            active: each == filter,
        })
        .collect();
        let searched = query.to_lowercase();
        Self {
            near: Near::of(staff, files),
            filter,
            filters,
            address: address(id, Tab::Warnings, &[]),
            deletes: staff.rights.deletes_discipline,
            is_empty: warnings.as_ref().is_some_and(Vec::is_empty),
            rows: warnings.map(|warnings| {
                warnings
                    .into_iter()
                    .filter(|warning| warning.is_in(filter) && warning.says(&searched))
                    .map(|warning| warning.row(staff, files, zone))
                    .collect()
            }),
            no_match: text(if filter == IN_FORCE && query.is_empty() {
                "sx_no_active_warning"
            } else {
                "sx_no_match_desc"
            }),
            everything: address(id, Tab::Warnings, &[("filter", ALL)]),
            query,
        }
    }
}

impl Warning {
    /// `None` when the bot doesn't answer, or keeps them from the member.
    pub async fn ask_all(visit: &Visit) -> Option<Vec<Self>> {
        let answer =
            read_answer::<Answer>(staff::warnings::read(visit.engine(), visit.member.clone()))
                .await?;
        Some(answer.warnings)
    }

    /// `by Nora`.
    pub fn by(&self) -> Option<String> {
        let name = self.issued_by_tag.as_ref()?;
        Some(text_with("sx_by", &[("name", name)]))
    }

    fn is_in(&self, filter: &str) -> bool {
        match filter {
            ALL => true,
            EXPIRED => !self.is_active,
            _ => self.is_active,
        }
    }

    fn says(&self, searched: &str) -> bool {
        [
            self.staff_display_name.as_deref(),
            Some(&self.reason),
            self.issued_by_tag.as_deref(),
            Some(&self.staff_user_id),
        ]
        .into_iter()
        .flatten()
        .any(|written| written.to_lowercase().contains(searched))
    }

    fn row(self, staff: &Staff, files: &MemberFiles, zone: &Tz) -> Row {
        let member = staff.member(&self.staff_user_id);
        let by = self.by();
        let name = self
            .staff_display_name
            .filter(|name| !name.is_empty())
            .or_else(|| member.map(Member::name));
        let avatar = self
            .staff_avatar_url
            .as_deref()
            .or_else(|| member?.avatar_url.as_deref());
        Row {
            member: files.show(&self.staff_user_id, name.as_deref(), avatar),
            grade: member.map_or(self.staff_user_id, |member| member.grade.clone()),
            by,
            date: precisely(&self.created_at, zone),
            ago: from_now(&self.created_at, zone),
            expires: self
                .expires_at
                .filter(|_| self.is_active)
                .map(|end| text_with("sx_expires", &[("when", &from_now(&end, zone))])),
            id: self.id,
            reason: self.reason,
            is_active: self.is_active,
        }
    }
}

impl Near {
    fn of(staff: &Staff, files: &MemberFiles) -> Option<Self> {
        let mut near: Vec<_> = staff
            .active()
            .filter(|member| staff.config.is_near(member))
            .collect();
        if near.is_empty() {
            return None;
        }
        near.sort_by_key(|member| -member.warnings());
        let said = |name: &str, count: i64| text_with(name, &[("n", &number(count))]);
        Some(Self {
            title: said("sx_near_threshold_title", near.len() as i64),
            text: said("sx_near_threshold_desc", staff.config.threshold()),
            members: near
                .into_iter()
                .take(MOST_NEAR)
                .map(|member| Close {
                    member: files.show(
                        &member.user_id,
                        Some(&member.name()),
                        member.avatar_url.as_deref(),
                    ),
                    meter: staff.config.meter(member.warnings()),
                })
                .collect(),
        })
    }
}

/// The dialog that warns a member.
#[derive(Serialize)]
pub struct WarningForm {
    members: Vec<Choice>,
    /// How many warnings each one would have.
    next: HashMap<String, i64>,
    /// What to show for each of these counts.
    stages: Vec<Stage>,
    /// What happens once the threshold is reached.
    effect: String,
}

#[derive(Serialize)]
struct Stage {
    count: i64,
    meter: Meter,
    is_reached: bool,
}

impl WarningForm {
    pub fn of(staff: &Staff, config: &Config) -> Self {
        let next: HashMap<_, _> = staff
            .active()
            .map(|member| (member.user_id.clone(), member.warnings() + 1))
            .collect();
        let counts: BTreeSet<i64> = next.values().copied().collect();
        let threshold = config.warns_to_demote();
        Self {
            members: staff.choices(),
            stages: counts
                .into_iter()
                .map(|count| Stage {
                    count,
                    meter: config.meter(count),
                    is_reached: threshold > 0 && count >= threshold,
                })
                .collect(),
            next,
            effect: text(if config.is_automatic() {
                "sx_reaches_threshold_auto"
            } else {
                "sx_reaches_threshold_validation"
            }),
        }
    }
}
