//! The grades of the staff and its poles: the ladder each pole climbs, the grades
//! of each pole with who holds them, the roles Discord gives the staff, and the
//! panels that list it on Discord.
mod poles;
mod settings;

use runique::prelude::*;

use super::organisation::Organisation;
use crate::staff_management::{Staff, Tab, address};
use pages_core::dashboard::shared::{
    forms::form_choices::Choice,
    people::shown_members::MemberFiles,
    writing::translated_texts::{text, text_with},
};
use poles::{GradeRow, Ladder, PoleCard, Step};
use settings::Settings;

/// As `components/staff/roles.html` takes it.
#[derive(Serialize)]
pub struct Roles {
    summary: String,
    edits: bool,
    /// Only when one of them has two grades or more.
    ladders: Vec<Ladder>,
    poles: Vec<PoleCard>,
    unlinked: Vec<GradeRow>,
    is_empty: bool,
    /// Every grade in the order of promotion, for `roles_tab.js`.
    order: String,
    new_grade: String,
    new_pole: String,
    levels: String,
    settings: Settings,
}

/// What a page of the tab is made from.
pub struct Known<'a> {
    pub staff: &'a Staff,
    pub organisation: &'a Organisation,
    pub files: &'a MemberFiles<'a>,
    pub guild_id: &'a str,
    pub here: String,
    /// The server's roles, without their `@`.
    pub roles: Vec<Choice>,
    pub texts: Vec<Choice>,
    pub voices: Vec<Choice>,
    /// The staff's own server, with its channels.
    pub staff_server: Option<StaffServer>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffServer {
    staff_guild_id: Option<String>,
    staff_guild_name: Option<String>,
    #[serde(default)]
    channels: Vec<Choice>,
    #[serde(default)]
    voice_channels: Vec<Choice>,
}

impl Known<'_> {
    /// The tab with `opened` over it.
    pub fn address(&self, opened: &[(&str, &str)]) -> String {
        address(self.guild_id, Tab::Grades, opened)
    }

    pub fn role_name(&self, id: &str) -> String {
        let role = self.roles.iter().find(|role| role.id == id);
        role.map_or_else(|| id.to_string(), |role| role.name.clone())
    }

    fn holders(&self, grade: &str) -> Vec<&crate::staff_management::answer::Member> {
        let active = self.staff.active();
        active.filter(|member| member.grade == grade).collect()
    }
}

impl Roles {
    pub fn of(known: &Known) -> Self {
        let organisation = known.organisation;
        let edits = known.staff.rights.writes_grades;
        let ladders: Vec<_> = organisation
            .poles
            .iter()
            .map(|pole| (pole.name.clone(), Some(pole.id.as_str())))
            .chain([(text("sx_ladder_unattached"), None)])
            .map(|(name, pole)| Ladder {
                name,
                steps: organisation
                    .grades_of(pole)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .map(|grade| Step {
                        name: grade.name.clone(),
                        color: organisation.color_of(&grade.name),
                        count: known.holders(&grade.name).len(),
                    })
                    .collect(),
            })
            .filter(|ladder| !ladder.steps.is_empty())
            .collect();
        Self {
            summary: text_with(
                "sx_roles_summary",
                &[
                    ("h", &organisation.poles.len().to_string()),
                    ("r", &organisation.grades.len().to_string()),
                ],
            ),
            edits,
            ladders: if ladders.iter().any(|ladder| ladder.steps.len() > 1) {
                ladders
            } else {
                Vec::new()
            },
            poles: organisation
                .poles
                .iter()
                .map(|pole| PoleCard::of(known, pole))
                .collect(),
            unlinked: organisation
                .grades_of(None)
                .map(|grade| GradeRow::of(known, grade))
                .collect(),
            is_empty: organisation.poles.is_empty() && organisation.grades.is_empty(),
            order: organisation.order(),
            new_grade: known.address(&[("role", "new")]),
            new_pole: known.address(&[("pole", "new")]),
            levels: known.address(&[("levels", "all")]),
            settings: Settings::of(known),
        }
    }
}
