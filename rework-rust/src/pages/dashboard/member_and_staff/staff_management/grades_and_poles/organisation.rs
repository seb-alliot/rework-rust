//! The grades of the staff and the poles they belong to: the order they are in,
//! and who may move whom.
use std::collections::HashSet;

use runique::prelude::serde_json;
use runique::prelude::*;

use crate::staff_management::{answer::Member, as_json};
use dashboard_frame::visit::member_visit::Visit;
use guild_staff::{self as staff, organisation::poles};
use tools::{answers::route_answers::read_answer, page::icon_names::known_icon};

/// `/staff/roles`.
#[derive(Deserialize)]
struct Grades {
    roles: Vec<Grade>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Grade {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub color: Option<String>,
    pub hierarchy_id: Option<String>,
    pub level: Option<i64>,
    #[serde(default)]
    pub is_responsable: bool,
    sort_order: Option<i64>,
    created_at: Option<DateTime<Utc>>,
    pub discord_role_id: Option<String>,
    pub clearance_level_id: Option<String>,
}

/// `/staff/hierarchies`.
#[derive(Deserialize)]
struct Hierarchies {
    hierarchies: Vec<Pole>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pole {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
    pub icon: Option<String>,
    sort_order: Option<i64>,
    created_at: Option<DateTime<Utc>>,
    pub parent_hierarchy_id: Option<String>,
    pub responsable_user_id: Option<String>,
    is_staff: Option<bool>,
    enabled: Option<bool>,
    pub description: Option<String>,
    pub discord_role_id: Option<String>,
    pub pole_role_id: Option<String>,
    pub separator_style: Option<String>,
    pub separator_role_id: Option<String>,
    /// Who was put in it.
    #[serde(default)]
    pub member_grades: Vec<serde_json::Value>,
}

/// As `components/staff/hierarchy_icon.html` takes it.
#[derive(Clone, Serialize)]
pub struct PoleLook {
    pub name: String,
    pub icon: String,
    pub icon_is_name: bool,
    color: String,
}

impl Pole {
    pub fn is_off_staff(&self) -> bool {
        self.is_staff == Some(false)
    }

    /// Its icon is an emoji, or the name of one of the site's.
    pub fn look(&self) -> PoleLook {
        PoleLook::of(&self.name, self.icon.as_deref(), self.color.as_deref())
    }
}

impl PoleLook {
    /// `icon`: one of Kotbo's icons by its name, or an emoji.
    pub fn of(name: &str, icon: Option<&str>, color: Option<&str>) -> Self {
        let icon = icon.unwrap_or_default().to_string();
        let is_named = icon.starts_with(|first: char| first.is_ascii_alphabetic())
            && icon
                .chars()
                .all(|each| each.is_ascii_alphanumeric() || matches!(each, '-' | '_'));
        let known = is_named.then(|| known_icon(&icon));
        Self {
            name: name.to_string(),
            icon_is_name: matches!(known, Some(Some(_))),
            icon: known.map_or(icon, Option::unwrap_or_default),
            color: color.unwrap_or_default().to_string(),
        }
    }
}

/// Whom a member may act on: the poles they lead, with those under them. `None`
/// when nothing holds them.
pub type Scope = Option<HashSet<String>>;

/// Both in their order, the highest grade first.
#[derive(Default)]
pub struct Organisation {
    pub grades: Vec<Grade>,
    pub poles: Vec<Pole>,
}

/// A grade, as the scripts that move them read it.
#[derive(Serialize)]
struct OrderedGrade<'a> {
    id: &'a str,
    level: i64,
    pole: Option<&'a str>,
}

impl Organisation {
    /// Every grade from the highest, for the scripts that move them.
    pub fn order(&self) -> String {
        let grades = self.grades.iter().map(|grade| OrderedGrade {
            id: &grade.id,
            level: grade.level.unwrap_or_default(),
            pole: grade.hierarchy_id.as_deref(),
        });
        as_json(&grades.collect::<Vec<_>>())
    }

    /// Empty when the bot doesn't answer.
    pub async fn ask(visit: &Visit) -> Self {
        let (grades, poles) = tokio::join!(
            read_answer::<Grades>(staff::organisation::roles::read(
                visit.engine(),
                visit.member.clone()
            )),
            read_answer::<Hierarchies>(poles::read(visit.engine(), visit.member.clone())),
        );
        let mut grades = grades.map_or_else(Vec::new, |answer| answer.roles);
        grades.sort_by_key(|grade| {
            (
                -grade.level.unwrap_or_default(),
                grade.sort_order.unwrap_or_default(),
                grade.created_at,
            )
        });
        let mut poles = poles.map_or_else(Vec::new, |answer| answer.hierarchies);
        poles.sort_by_key(|pole| (pole.sort_order.unwrap_or_default(), pole.created_at));
        Self { grades, poles }
    }

    pub fn grade(&self, name: &str) -> Option<&Grade> {
        self.grades.iter().find(|grade| grade.name == name)
    }

    pub fn pole(&self, id: &str) -> Option<&Pole> {
        self.poles.iter().find(|pole| pole.id == id)
    }

    /// The highest first; those it doesn't know come last.
    pub fn place_of(&self, grade: &str) -> usize {
        let place = self.grades.iter().position(|each| each.name == grade);
        place.unwrap_or(usize::MAX)
    }

    /// The color of its role, or that of its pole; empty for none.
    pub fn color_of(&self, grade: &str) -> String {
        let Some(grade) = self.grade(grade) else {
            return String::new();
        };
        let pole = grade.hierarchy_id.as_deref().and_then(|id| self.pole(id));
        [
            grade.color.as_ref(),
            pole.and_then(|pole| pole.color.as_ref()),
        ]
        .into_iter()
        .flatten()
        .find(|color| !color.is_empty())
        .cloned()
        .unwrap_or_default()
    }

    /// `None`: the grades of no pole.
    pub fn grades_of(&self, pole: Option<&str>) -> impl Iterator<Item = &Grade> {
        self.grades
            .iter()
            .filter(move |grade| grade.hierarchy_id.as_deref() == pole)
    }

    /// The pole of the member's grade.
    pub fn main_pole(&self, member: &Member) -> Option<&str> {
        self.grade(&member.grade)?.hierarchy_id.as_deref()
    }

    pub fn poles_of<'a>(&'a self, member: &'a Member) -> Vec<&'a str> {
        let own = member.hierarchy_grades.iter();
        own.map(|grade| grade.hierarchy_id.as_str())
            .chain(self.main_pole(member))
            .collect()
    }

    pub fn scope_of(&self, user_id: &str) -> Scope {
        let mut scope: HashSet<_> = self
            .poles
            .iter()
            .filter(|pole| pole.responsable_user_id.as_deref() == Some(user_id))
            .map(|pole| pole.id.clone())
            .collect();
        if scope.is_empty() {
            return None;
        }
        // Until no pole is added: they may turn in circles.
        loop {
            let under: Vec<_> = self
                .poles
                .iter()
                .filter(|pole| {
                    let parent = pole.parent_hierarchy_id.as_ref();
                    parent.is_some_and(|parent| scope.contains(parent)) && !scope.contains(&pole.id)
                })
                .map(|pole| pole.id.clone())
                .collect();
            if under.is_empty() {
                return Some(scope);
            }
            scope.extend(under);
        }
    }

    pub fn may_act_on(&self, member: &Member, scope: &Scope) -> bool {
        scope.as_ref().is_none_or(|scope| {
            self.poles_of(member)
                .into_iter()
                .any(|pole| scope.contains(pole))
        })
    }

    /// The grades just above and just below the member's, in the pole they climb
    /// in: `None` where `scope` ends, or the ladder.
    pub fn around<'a>(
        &'a self,
        member: &'a Member,
        scope: &Scope,
    ) -> (Option<&'a str>, Option<&'a str>) {
        let pole = self
            .main_pole(member)
            .or_else(|| self.usual_grade(member).map(|(pole, _)| pole));
        let ladder: Vec<_> = self.grades_of(pole).collect();
        let Some(place) = ladder.iter().position(|grade| grade.name == member.grade) else {
            return (None, None);
        };
        let open = |place: usize| {
            let grade = ladder.get(place)?;
            let is_open = scope.as_ref().is_none_or(|scope| {
                let pole = grade.hierarchy_id.as_ref();
                pole.is_some_and(|pole| scope.contains(pole))
            });
            is_open.then_some(grade.name.as_str())
        };
        (place.checked_sub(1).and_then(open), open(place + 1))
    }

    /// The pole a member is looked at in first, with their grade there.
    pub fn usual_grade<'a>(&'a self, member: &'a Member) -> Option<(&'a str, &'a str)> {
        let own = &member.hierarchy_grades;
        let is_open = |pole: &Option<Pole>| {
            let enabled = pole.as_ref().and_then(|pole| pole.enabled);
            enabled != Some(false)
        };
        if let Some(grade) = own
            .iter()
            .find(|grade| is_open(&grade.hierarchy))
            .or_else(|| own.first())
        {
            return Some((&grade.hierarchy_id, &grade.grade));
        }
        let named = member.grade.trim().to_lowercase();
        self.grades.iter().find_map(|grade| {
            let pole = grade.hierarchy_id.as_deref()?;
            (grade.name.trim().to_lowercase() == named).then_some((pole, grade.name.as_str()))
        })
    }
}
