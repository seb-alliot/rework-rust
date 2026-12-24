//! The forms of a grade, of a pole and of a separator.
use runique::prelude::*;

use crate::staff_management::{
    grades_and_poles::{organisation::Pole, roles::Known},
    team::clearances::Level,
};
use pages_core::dashboard::shared::{
    discord::emojis::Emojis,
    forms::form_choices::{Choice, Color},
    writing::translated_texts::{text, text_with},
};

/// The weight of a first grade, and how far under the last one a new one goes.
const FIRST_WEIGHT: i64 = 100;

const WEIGHT_STEP: i64 = 10;

const USUAL_POLE_COLOR: &str = "#3b82f6";

const USUAL_POLE_ICON: &str = "🔵";

pub(super) const GREY: &str = "#949ba4";

/// The separators Kotbo makes, as `packages/shared/src/staffSeparator.ts` names
/// them.
const SEPARATORS: [&str; 7] = [
    "line", "heavy", "double", "brackets", "stars", "arrows", "rule",
];

#[derive(Serialize)]
pub(super) struct GradeForm {
    pub(super) title: String,
    /// Where it is sent.
    address: String,
    is_new: bool,
    submit: String,
    pub(super) name: String,
    discord_role: String,
    pub(super) pole: String,
    level: i64,
    pub(super) color: Option<Color>,
    is_chief: bool,
    clearance: String,
    clearances: Vec<Choice>,
    poles: Vec<Choice>,
    /// The names already taken, for a new one.
    taken: Vec<String>,
    closes_to: String,
}

#[derive(Serialize)]
pub(super) struct PoleForm {
    pub(super) title: String,
    /// Where it is sent.
    address: String,
    pub(super) name: String,
    description: String,
    pub(super) color: String,
    icon: String,
    /// What the preview draws: one of Kotbo's icons, by its name, or the emoji.
    shown_icon: String,
    icon_is_name: bool,
    is_staff: bool,
    discord_role: String,
    pole_role: String,
    separator: String,
    separator_role: String,
    /// The one Kotbo made, kept with a style.
    made_separator: String,
    suggested: String,
    separators: Vec<Separator>,
    /// How the suggested separator would read.
    suggestion: String,
    /// The choice of a pole role made with the pole.
    creates_role: String,
    leader: String,
    parent: String,
    members: Vec<Choice>,
    parents: Vec<Choice>,
    pub(super) emojis: Emojis,
    closes_to: String,
}

#[derive(Serialize)]
struct Separator {
    key: &'static str,
    name: String,
}

/// The name Discord gives the separator of `pole`, as
/// `packages/shared/src/staffSeparator.ts` writes it.
fn separator_name(style: &str, pole: &str) -> String {
    let name: String = pole.trim().to_uppercase().chars().take(60).collect();
    match style {
        "line" => format!("──── {name} ────"),
        "heavy" => format!("━━━ {name} ━━━"),
        "double" => format!("══ {name} ══"),
        "brackets" => format!("【 {name} 】"),
        "stars" => format!("✦ {name} ✦"),
        "arrows" => format!("» {name} «"),
        _ => "────────────────".to_string(),
    }
}

pub(super) fn poles_of(known: &Known, without: Option<&str>) -> Vec<Choice> {
    let poles = known.organisation.poles.iter();
    poles
        .filter(|pole| Some(pole.id.as_str()) != without)
        .map(|pole| Choice {
            id: pole.id.clone(),
            name: pole.name.clone(),
        })
        .collect()
}

impl GradeForm {
    pub(super) fn of(
        known: &Known,
        id: &str,
        inside: Option<&str>,
        levels: &[Level],
        closes_to: &str,
    ) -> Option<Self> {
        let organisation = known.organisation;
        let edited = organisation.grades.iter().find(|grade| grade.id == id);
        if edited.is_none() && id != "new" {
            return None;
        }
        let pole = edited
            .and_then(|grade| grade.hierarchy_id.as_deref())
            .or(inside.filter(|id| organisation.pole(id).is_some()));
        let last = organisation.grades_of(pole).last();
        let usual_level = last.map_or(FIRST_WEIGHT, |last| {
            (last.level.unwrap_or(20) - WEIGHT_STEP).max(1)
        });
        Some(Self {
            title: text(if edited.is_some() {
                "sm_title_edit_role"
            } else {
                "sm_btn_new_role"
            }),
            address: edited.map_or_else(
                || format!("{}/new/grade", known.here),
                |grade| format!("{}/grades/{}", known.here, grade.id),
            ),
            is_new: edited.is_none(),
            submit: text(if edited.is_some() {
                "common_save"
            } else {
                "sx_create_grade"
            }),
            name: edited.map(|grade| grade.name.clone()).unwrap_or_default(),
            discord_role: edited
                .and_then(|grade| grade.discord_role_id.clone())
                .unwrap_or_default(),
            pole: pole.unwrap_or_default().to_string(),
            level: edited.map_or(usual_level, |grade| grade.level.unwrap_or_default()),
            color: edited.map(|grade| Color {
                name: "color",
                label: text("sm_field_color_hex_optional"),
                value: grade.color.clone().unwrap_or_default(),
                usual: GREY,
            }),
            is_chief: edited.is_some_and(|grade| grade.is_responsable),
            clearance: edited
                .and_then(|grade| grade.clearance_level_id.clone())
                .unwrap_or_default(),
            clearances: levels
                .iter()
                .map(|level| Choice {
                    id: level.id.clone(),
                    name: level.name.clone(),
                })
                .collect(),
            poles: poles_of(known, None),
            taken: if edited.is_none() {
                organisation
                    .grades
                    .iter()
                    .map(|grade| grade.name.clone())
                    .collect()
            } else {
                Vec::new()
            },
            closes_to: closes_to.to_string(),
        })
    }
}

impl PoleForm {
    pub(super) fn of(known: &Known, id: &str, closes_to: &str) -> Option<Self> {
        let organisation = known.organisation;
        let edited = organisation.pole(id);
        if edited.is_none() && id != "new" {
            return None;
        }
        let kept = |value: Option<&Option<String>>| value.cloned().flatten().unwrap_or_default();
        let style = edited.and_then(|pole| pole.separator_style.clone());
        // The style most others have, for a list that looks the same.
        let mut counts: Vec<(&str, usize)> = SEPARATORS.iter().map(|style| (*style, 0)).collect();
        for pole in &organisation.poles {
            if Some(pole.id.as_str()) == edited.map(|pole| pole.id.as_str()) {
                continue;
            }
            if let Some(count) = counts
                .iter_mut()
                .find(|(each, _)| Some(*each) == pole.separator_style.as_deref())
            {
                count.1 += 1;
            }
        }
        let most = counts
            .iter()
            .map(|(_, count)| *count)
            .max()
            .unwrap_or_default();
        let suggested = counts
            .iter()
            .find(|(_, count)| most > 0 && *count == most)
            .map_or(SEPARATORS[0], |(style, _)| style);
        let mut members: Vec<_> = known
            .staff
            .active()
            .map(|member| Choice {
                id: member.user_id.clone(),
                name: member.name(),
            })
            .collect();
        members.sort_by_cached_key(|member| member.name.to_lowercase());
        let name = edited.map(|pole| pole.name.trim()).unwrap_or_default();
        let shown_name = if name.is_empty() { "…" } else { name };
        let look = edited
            .filter(|pole| pole.icon.as_ref().is_some_and(|icon| !icon.is_empty()))
            .map(Pole::look);
        Some(Self {
            title: text(if edited.is_some() {
                "sm_modal_edit_hierarchy_title"
            } else {
                "sm_btn_new_hierarchy"
            }),
            address: edited.map_or_else(
                || format!("{}/new/pole", known.here),
                |pole| format!("{}/poles/{}", known.here, pole.id),
            ),
            name: edited.map(|pole| pole.name.clone()).unwrap_or_default(),
            description: kept(edited.map(|pole| &pole.description)),
            color: edited
                .and_then(|pole| pole.color.clone())
                .filter(|color| !color.is_empty())
                .unwrap_or_else(|| USUAL_POLE_COLOR.to_string()),
            icon: edited
                .and_then(|pole| pole.icon.clone())
                .filter(|icon| !icon.is_empty())
                .unwrap_or_else(|| USUAL_POLE_ICON.to_string()),
            shown_icon: look
                .as_ref()
                .map_or_else(|| USUAL_POLE_ICON.to_string(), |look| look.icon.clone()),
            icon_is_name: look.as_ref().is_some_and(|look| look.icon_is_name),
            is_staff: edited.is_none_or(|pole| !pole.is_off_staff()),
            discord_role: kept(edited.map(|pole| &pole.discord_role_id)),
            pole_role: kept(edited.map(|pole| &pole.pole_role_id)),
            separator: style.unwrap_or_else(|| {
                let has_role = edited.is_some_and(|pole| pole.separator_role_id.is_some());
                if has_role {
                    "role".into()
                } else {
                    String::new()
                }
            }),
            separator_role: kept(edited.map(|pole| &pole.separator_role_id)),
            made_separator: kept(edited.map(|pole| &pole.separator_role_id)),
            suggested: suggested.to_string(),
            separators: SEPARATORS
                .iter()
                .map(|key| Separator {
                    key,
                    name: separator_name(key, shown_name),
                })
                .collect(),
            suggestion: text_with(
                "sx_sep_suggest",
                &[("name", &separator_name(suggested, shown_name))],
            ),
            creates_role: text_with("sx_pole_role_create", &[("name", shown_name)]),
            leader: kept(edited.map(|pole| &pole.responsable_user_id)),
            parent: kept(edited.map(|pole| &pole.parent_hierarchy_id)),
            members,
            parents: poles_of(known, edited.map(|pole| pole.id.as_str())),
            emojis: Emojis::of(known.guild_id),
            closes_to: closes_to.to_string(),
        })
    }
}
