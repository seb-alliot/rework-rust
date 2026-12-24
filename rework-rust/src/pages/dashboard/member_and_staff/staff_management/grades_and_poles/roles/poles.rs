//! A pole with its grades, and who holds them.
use runique::prelude::*;

use super::{Known, settings::confirmation_text};
use crate::staff_management::{
    grades_and_poles::organisation::{Grade, Pole, PoleLook},
    team::person::DEEDS,
};
use pages_core::dashboard::shared::{
    forms::menu_items::MenuItem,
    people::shown_members::ShownMember,
    writing::translated_texts::{text, text_with},
};

/// The holders drawn beside a grade; the others are counted.
const MOST_DRAWN: usize = 4;

#[derive(Serialize)]
pub(super) struct Ladder {
    pub(super) name: String,
    pub(super) steps: Vec<Step>,
}

#[derive(Serialize)]
pub(super) struct Step {
    pub(super) name: String,
    pub(super) color: String,
    pub(super) count: usize,
}

#[derive(Serialize)]
pub(super) struct PoleCard {
    pub(super) id: String,
    pub(super) name: String,
    look: PoleLook,
    is_off_staff: bool,
    description: String,
    pole_role: Option<String>,
    leader: Option<ShownMember>,
    led_by: Option<String>,
    parent: Option<String>,
    pub(super) grades: Vec<GradeRow>,
    menu: Vec<MenuItem>,
    menu_label: String,
    new_grade: String,
}

#[derive(Serialize)]
pub(super) struct GradeRow {
    pub(super) id: String,
    pub(super) name: String,
    color: String,
    is_chief: bool,
    detail: String,
    holders: Vec<ShownMember>,
    more: Option<String>,
    holder_names: String,
    menu: Vec<MenuItem>,
    menu_label: String,
    move_label: String,
}

impl PoleCard {
    pub(super) fn of(known: &Known, pole: &Pole) -> Self {
        let organisation = known.organisation;
        let new_grade = known.address(&[("role", "new"), ("in", &pole.id)]);
        let grades: Vec<_> = organisation.grades_of(Some(&pole.id)).collect();
        let leader = pole.responsable_user_id.as_deref().and_then(|id| {
            let member = known.staff.member(id)?;
            let name = member.name();
            Some(
                known
                    .files
                    .show(id, Some(&name), member.avatar_url.as_deref()),
            )
        });
        let children = organisation
            .poles
            .iter()
            .filter(|each| each.parent_hierarchy_id.as_ref() == Some(&pole.id))
            .count();
        let impacts: Vec<_> = [
            ("sm_impact_hierarchy_roles", grades.len()),
            ("sm_impact_hierarchy_members", pole.member_grades.len()),
            ("sm_impact_hierarchy_children", children),
        ]
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .map(|(name, count)| text_with(name, &[("n", &count.to_string())]))
        .collect();
        let menu = vec![
            MenuItem {
                label: text("sx_add_grade_here"),
                icon: "plus",
                href: new_grade.clone(),
                ..Default::default()
            },
            MenuItem {
                label: text("sm_title_import_members"),
                description: text("sx_import_desc"),
                icon: "download",
                href: known.address(&[("import", &pole.id)]),
                ..Default::default()
            },
            MenuItem {
                label: text("sm_title_edit_hierarchy"),
                icon: "pencil",
                href: known.address(&[("pole", &pole.id)]),
                ..Default::default()
            },
            MenuItem {
                label: text("sm_title_delete_hierarchy"),
                icon: "trash-2",
                sends: format!("{}/poles/{}/delete", known.here, pole.id),
                form: DEEDS,
                tone: "danger",
                confirms: confirmation_text(
                    &text("sm_confirm_delete_hierarchy_title"),
                    &text("sm_confirm_delete_hierarchy_desc"),
                    &impacts,
                ),
                ..Default::default()
            },
        ];
        Self {
            id: pole.id.clone(),
            name: pole.name.clone(),
            look: pole.look(),
            is_off_staff: pole.is_off_staff(),
            description: pole.description.clone().unwrap_or_default(),
            pole_role: pole
                .pole_role_id
                .as_deref()
                .map(|id| text_with("sx_pole_role_badge", &[("name", &known.role_name(id))])),
            led_by: leader
                .as_ref()
                .map(|leader| text_with("sx_led_by", &[("name", &leader.name)])),
            leader,
            parent: pole
                .parent_hierarchy_id
                .as_deref()
                .and_then(|id| organisation.pole(id))
                .map(|parent| text_with("sx_reports_to", &[("name", &parent.name)])),
            grades: grades
                .into_iter()
                .map(|grade| GradeRow::of(known, grade))
                .collect(),
            menu_label: text_with("sx_hierarchy_menu", &[("name", &pole.name)]),
            menu,
            new_grade,
        }
    }
}

impl GradeRow {
    pub(super) fn of(known: &Known, grade: &Grade) -> Self {
        let holders = known.holders(&grade.name);
        let linked = grade.discord_role_id.as_deref().map_or_else(
            || text("sm_role_custom"),
            |id| format!("@{}", known.role_name(id)),
        );
        let weight = text_with(
            "sm_role_weight_label",
            &[("level", &grade.level.unwrap_or_default().to_string())],
        );
        let mut impacts = Vec::new();
        // Blacklisted ones too, whatever the case of the grade.
        let wearers = known.staff.members.iter();
        let wearers = wearers
            .filter(|member| member.grade.to_lowercase() == grade.name.to_lowercase())
            .count();
        if wearers > 0 {
            impacts.push(text_with(
                "sm_impact_role_members",
                &[("n", &wearers.to_string())],
            ));
        }
        if let Some(pole) = grade
            .hierarchy_id
            .as_deref()
            .and_then(|id| known.organisation.pole(id))
        {
            impacts.push(text_with(
                "sm_impact_role_hierarchy",
                &[("name", &pole.name)],
            ));
        }
        let menu = vec![
            MenuItem {
                label: text("sm_title_edit_role"),
                icon: "pencil",
                href: known.address(&[("role", &grade.id)]),
                ..Default::default()
            },
            MenuItem {
                label: text("sm_title_delete_role"),
                icon: "trash-2",
                sends: format!("{}/grades/{}/delete", known.here, grade.id),
                form: DEEDS,
                tone: "danger",
                confirms: confirmation_text(
                    &text_with("sm_confirm_delete_role_title", &[("name", &grade.name)]),
                    &text("sm_confirm_delete_role_desc"),
                    &impacts,
                ),
                ..Default::default()
            },
        ];
        Self {
            id: grade.id.clone(),
            name: grade.name.clone(),
            color: grade.color.clone().unwrap_or_default(),
            is_chief: grade.is_responsable,
            detail: format!("{linked} · {weight}"),
            holder_names: holders
                .iter()
                .map(|member| member.name())
                .collect::<Vec<_>>()
                .join(", "),
            more: (holders.len() > MOST_DRAWN).then(|| format!("+{}", holders.len() - MOST_DRAWN)),
            holders: holders
                .iter()
                .take(MOST_DRAWN)
                .map(|member| {
                    let name = member.name();
                    known
                        .files
                        .show(&member.user_id, Some(&name), member.avatar_url.as_deref())
                })
                .collect(),
            menu,
            menu_label: text_with("sx_role_menu", &[("name", &grade.name)]),
            move_label: text_with("sx_move_role_hint", &[("name", &grade.name)]),
        }
    }
}
