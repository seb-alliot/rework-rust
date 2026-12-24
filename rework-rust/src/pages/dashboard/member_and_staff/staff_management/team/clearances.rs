//! The clearances of a member, for information: the levels their grades give
//! them, and those picked for them, which come first.
use std::collections::HashMap;

use runique::prelude::*;

use crate::staff_management::{
    answer::Member,
    grades_and_poles::organisation::{Grade, Organisation, Pole},
};
use guild_staff::team::clearance_levels;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    forms::form_choices::Choice,
    page::member_visit::Visit,
    writing::translated_texts::{text, text_with},
};

/// `/staff/clearance-levels`.
#[derive(Deserialize)]
struct Answer {
    levels: Vec<Level>,
}

#[derive(Deserialize)]
pub struct Level {
    pub id: String,
    pub name: String,
    pub rank: i64,
    pub color: Option<String>,
}

impl Level {
    /// The lowest first; `None` when the bot doesn't answer.
    pub async fn ask_all(visit: &Visit) -> Option<Vec<Self>> {
        let answer =
            read_answer::<Answer>(clearance_levels::read(visit.engine(), visit.member.clone()))
                .await?;
        let mut levels = answer.levels;
        levels.sort_by_cached_key(|level| (level.rank, level.name.to_lowercase()));
        Some(levels)
    }
}

/// As `components/staff/member_file.html` takes it.
#[derive(Serialize)]
pub struct Clearances {
    writes: bool,
    levels: Vec<Choice>,
    /// The level picked, empty for the one of the grades, said by `usual`.
    general: String,
    usual: String,
    poles: Vec<Access>,
    /// Those where the member has none yet.
    others: Vec<Access>,
}

#[derive(Serialize)]
struct Access {
    pole_id: String,
    pole: String,
    /// Where it comes from.
    source: String,
    level: String,
    usual: String,
}

/// A level, with the grade it comes from.
type Inherited<'a> = (&'a Level, &'a Grade);

impl Clearances {
    pub fn of(
        member: &Member,
        organisation: &Organisation,
        levels: &[Level],
        writes: bool,
    ) -> Self {
        let known = |id: Option<&String>| {
            let id = id.filter(|id| levels.iter().any(|level| level.id == **id));
            id.cloned()
        };
        let (general, by_pole) = inherited(member, organisation, levels);
        let access = |pole: &Pole| {
            let picked = known(
                member
                    .pole_clearances
                    .as_ref()
                    .and_then(|picked| picked.get(&pole.id)),
            );
            let inherited = by_pole.get(pole.id.as_str());
            Access {
                pole_id: pole.id.clone(),
                pole: pole.name.clone(),
                source: match inherited {
                    Some((_, grade)) if picked.is_none() => {
                        text_with("sx_clr_source_role", &[("role", &grade.name)])
                    }
                    _ => text("sx_clr_source_manual"),
                },
                usual: inherited_level_text(inherited),
                level: picked.unwrap_or_default(),
            }
        };
        let (poles, others) = organisation.poles.iter().map(access).partition(|access| {
            !access.level.is_empty() || by_pole.contains_key(access.pole_id.as_str())
        });
        Self {
            writes,
            levels: levels
                .iter()
                .map(|level| Choice {
                    id: level.id.clone(),
                    name: level.name.clone(),
                })
                .collect(),
            general: known(member.general_clearance_id.as_ref()).unwrap_or_default(),
            usual: inherited_level_text(general.as_ref()),
            poles,
            others,
        }
    }
}

/// What is in force when no level is picked.
fn inherited_level_text(inherited: Option<&Inherited>) -> String {
    inherited.map_or_else(
        || text("sx_clr_none"),
        |(level, grade)| {
            text_with(
                "sx_clr_inherited",
                &[("level", &level.name), ("role", &grade.name)],
            )
        },
    )
}

/// The highest level of the member's grades, and the highest in each pole.
fn inherited<'a>(
    member: &Member,
    organisation: &'a Organisation,
    levels: &'a [Level],
) -> (Option<Inherited<'a>>, HashMap<&'a str, Inherited<'a>>) {
    let own = member.hierarchy_grades.iter().map(|held| &held.grade);
    let names: Vec<_> = own
        .chain([&member.grade])
        .map(|name| name.to_lowercase())
        .collect();
    let mut general: Option<Inherited> = None;
    let mut by_pole: HashMap<&str, Inherited> = HashMap::new();
    for grade in &organisation.grades {
        let level = levels
            .iter()
            .find(|level| grade.clearance_level_id.as_ref() == Some(&level.id));
        let Some(level) = level.filter(|_| names.contains(&grade.name.to_lowercase())) else {
            continue;
        };
        let is_higher = |current: Option<&Inherited>| {
            current.is_none_or(|(current, _)| level.rank > current.rank)
        };
        if is_higher(general.as_ref()) {
            general = Some((level, grade));
        }
        if let Some(pole) = grade.hierarchy_id.as_deref()
            && is_higher(by_pole.get(pole))
        {
            by_pole.insert(pole, (level, grade));
        }
    }
    (general, by_pole)
}
