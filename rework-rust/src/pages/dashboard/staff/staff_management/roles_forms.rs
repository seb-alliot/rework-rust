//! The dialogs of the grades tab, each opened by its address: a grade, a pole,
//! the import of a Discord role, the clearance levels, a panel listing the staff.
use runique::prelude::{serde_json::Value, *};

use super::{Asked, clearances::Level, organisation::Pole, roles::Known};
use crate::guild::staff::list_panels;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    emojis::Emojis,
    form_choices::{Choice, Color},
    translated_texts::{text, text_with},
};

/// The weight of a first grade, and how far under the last one a new one goes.
const FIRST_WEIGHT: i64 = 100;
const WEIGHT_STEP: i64 = 10;
const USUAL_POLE_COLOR: &str = "#3b82f6";
const USUAL_POLE_ICON: &str = "🔵";
const GREY: &str = "#949ba4";
/// The separators Kotbo makes, as `packages/shared/src/staffSeparator.ts` names
/// them.
const SEPARATORS: [&str; 7] = [
    "line", "heavy", "double", "brackets", "stars", "arrows", "rule",
];

/// As `components/staff/roles_forms.html` takes them.
#[derive(Default, Serialize)]
pub struct RoleDialogs {
    /// The server's roles, without their `@`, and its channels.
    roles: Vec<Choice>,
    channels: Vec<Choice>,
    /// The panel of the page, for who edits: it stays when a dialog is drawn again.
    emojis: Option<Emojis>,
    grade: Option<GradeForm>,
    pole: Option<PoleForm>,
    import: Option<ImportForm>,
    levels: Option<LevelsForm>,
    panel: Option<PanelForm>,
}

#[derive(Serialize)]
struct GradeForm {
    title: String,
    /// Where it is sent.
    address: String,
    is_new: bool,
    submit: String,
    name: String,
    discord_role: String,
    pole: String,
    level: i64,
    color: Option<Color>,
    is_chief: bool,
    clearance: String,
    clearances: Vec<Choice>,
    poles: Vec<Choice>,
    /// The names already taken, for a new one.
    taken: Vec<String>,
    closes_to: String,
}

#[derive(Serialize)]
struct PoleForm {
    title: String,
    /// Where it is sent.
    address: String,
    name: String,
    description: String,
    color: String,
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
    emojis: Emojis,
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

/// What an import did: who got the grade, who had it already, and both.
#[derive(Clone, Copy, Serialize)]
pub struct Imported {
    imported: i64,
    skipped: i64,
    total: i64,
}

impl Imported {
    pub fn of(answer: &Value) -> Self {
        let count = |name: &str| answer.get(name).and_then(Value::as_i64).unwrap_or_default();
        Self {
            imported: count("imported"),
            skipped: count("skipped"),
            total: count("total"),
        }
    }
}

#[derive(Serialize)]
struct ImportForm {
    title: String,
    /// Where it is sent.
    address: String,
    role: String,
    grade: String,
    grades: Vec<String>,
    /// Once it is done, in place of its fields.
    imported: Option<Imported>,
    closes_to: String,
}

#[derive(Serialize)]
struct LevelsForm {
    levels: Vec<ShownLevel>,
    form_title: String,
    submit: String,
    /// Where it is sent.
    address: String,
    name: String,
    color: Color,
    rank: String,
    /// Back to a new level, while one is edited.
    cancel: Option<String>,
    closes_to: String,
}

#[derive(Serialize)]
struct ShownLevel {
    name: String,
    color: String,
    rank: String,
    edit: String,
    edit_label: String,
    delete: String,
    delete_label: String,
    confirms: String,
}

/// `/staff/list-panels`.
#[derive(Deserialize)]
struct PanelsAnswer {
    panels: Vec<Panel>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Panel {
    id: String,
    title: String,
    channel_id: String,
    hierarchy_id: Option<String>,
}

/// As `components/staff/roles.html` lists them.
#[derive(Serialize)]
pub struct Panels {
    edits: bool,
    new: String,
    rows: Vec<PanelRow>,
}

#[derive(Serialize)]
struct PanelRow {
    title: String,
    detail: String,
    edit: String,
    delete: String,
}

#[derive(Serialize)]
struct PanelForm {
    title: String,
    /// Where it is sent.
    address: String,
    name: String,
    channel: String,
    pole: String,
    poles: Vec<Choice>,
    closes_to: String,
}

impl Panels {
    pub async fn ask(visit: &crate::pages::dashboard::shared::member_visit::Visit) -> Vec<Panel> {
        let answer =
            read_answer::<PanelsAnswer>(list_panels::read(visit.engine(), visit.member.clone()))
                .await;
        answer.map_or_else(Vec::new, |answer| answer.panels)
    }

    pub fn of(known: &Known, panels: &[Panel]) -> Self {
        let channel = |id: &str| {
            let found = known.texts.iter().find(|channel| channel.id == id);
            found.map_or_else(|| format!("#{id}"), |channel| channel.name.clone())
        };
        Self {
            edits: known.staff.rights.manages,
            new: known.address(&[("panel", "new")]),
            rows: panels
                .iter()
                .map(|panel| PanelRow {
                    title: panel.title.clone(),
                    detail: format!(
                        "{} · {}",
                        channel(&panel.channel_id),
                        panel
                            .hierarchy_id
                            .as_deref()
                            .and_then(|id| known.organisation.pole(id))
                            .map_or_else(|| text("slp_all_grades"), |pole| pole.name.clone())
                    ),
                    edit: known.address(&[("panel", &panel.id)]),
                    delete: format!("{}/panels/{}/delete", known.here, panel.id),
                })
                .collect(),
        }
    }
}

impl RoleDialogs {
    pub fn of(known: &Known, asked: &Asked, levels: &[Level], panels: &[Panel]) -> Self {
        let rights = &known.staff.rights;
        let closes_to = known.address(&[]);
        let mut dialogs = Self {
            roles: known.roles.clone(),
            channels: known.texts.clone(),
            ..Self::default()
        };
        if !rights.writes_grades {
            return dialogs;
        }
        dialogs.emojis = Some(Emojis::of(known.guild_id));
        dialogs.grade = asked
            .role
            .as_deref()
            .and_then(|id| GradeForm::of(known, id, asked.inside.as_deref(), levels, &closes_to));
        dialogs.pole = asked
            .pole
            .as_deref()
            .and_then(|id| PoleForm::of(known, id, &closes_to));
        dialogs.import = asked.import.as_deref().and_then(|id| {
            let pole = known.organisation.pole(id)?;
            let grades: Vec<_> = known
                .organisation
                .grades_of(Some(id))
                .map(|grade| grade.name.clone())
                .collect();
            Some(ImportForm {
                title: text_with("sm_modal_import_title", &[("name", &pole.name)]),
                address: format!("{}/poles/{id}/import", known.here),
                imported: asked.imported,
                role: pole.discord_role_id.clone().unwrap_or_default(),
                grade: grades.last().cloned().unwrap_or_default(),
                grades,
                closes_to: closes_to.clone(),
            })
        });
        dialogs.levels = asked
            .levels
            .as_deref()
            .map(|edited| LevelsForm::of(known, levels, edited, &closes_to));
        if rights.manages {
            dialogs.panel = asked.panel.as_deref().and_then(|id| {
                let panel = panels.iter().find(|panel| panel.id == id);
                if panel.is_none() && id != "new" {
                    return None;
                }
                Some(PanelForm {
                    title: text(if panel.is_some() {
                        "slp_edit"
                    } else {
                        "slp_new"
                    }),
                    address: panel.map_or_else(
                        || format!("{}/new/panel", known.here),
                        |panel| format!("{}/panels/{}", known.here, panel.id),
                    ),
                    name: panel
                        .map_or_else(|| text("slp_default_title"), |panel| panel.title.clone()),
                    channel: panel
                        .map(|panel| panel.channel_id.clone())
                        .unwrap_or_default(),
                    pole: panel
                        .and_then(|panel| panel.hierarchy_id.clone())
                        .unwrap_or_default(),
                    poles: poles_of(known, None),
                    closes_to: closes_to.clone(),
                })
            });
        }
        dialogs
    }
}

fn poles_of(known: &Known, without: Option<&str>) -> Vec<Choice> {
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
    fn of(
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
    fn of(known: &Known, id: &str, closes_to: &str) -> Option<Self> {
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
            separator: style.clone().unwrap_or_else(|| {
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

impl LevelsForm {
    fn of(known: &Known, levels: &[Level], edited: &str, closes_to: &str) -> Self {
        let editing = levels.iter().find(|level| level.id == edited);
        Self {
            levels: levels
                .iter()
                .rev()
                .map(|level| ShownLevel {
                    name: level.name.clone(),
                    color: level.color.clone().unwrap_or_default(),
                    rank: text_with("sx_clr_rank_value", &[("rank", &level.rank.to_string())]),
                    edit: known.address(&[("levels", &level.id)]),
                    edit_label: text_with("sx_clr_edit", &[("name", &level.name)]),
                    delete: format!("{}/levels/{}/delete", known.here, level.id),
                    delete_label: text_with("sx_clr_delete_title", &[("name", &level.name)]),
                    confirms: format!(
                        "{}\n\n{}",
                        text_with("sx_clr_delete_title", &[("name", &level.name)]),
                        text("sx_clr_delete_desc")
                    ),
                })
                .collect(),
            form_title: editing.map_or_else(
                || text("sx_clr_form_new"),
                |level| text_with("sx_clr_form_edit", &[("name", &level.name)]),
            ),
            submit: text(if editing.is_some() {
                "common_save"
            } else {
                "sx_clr_create"
            }),
            address: editing.map_or_else(
                || format!("{}/new/level", known.here),
                |level| format!("{}/levels/{}", known.here, level.id),
            ),
            name: editing.map(|level| level.name.clone()).unwrap_or_default(),
            color: Color {
                name: "color",
                label: text("sm_field_color_hex_optional"),
                value: editing
                    .and_then(|level| level.color.clone())
                    .unwrap_or_default(),
                usual: GREY,
            },
            rank: editing
                .map(|level| level.rank.to_string())
                .unwrap_or_default(),
            cancel: editing.map(|_| known.address(&[("levels", "all")])),
            closes_to: closes_to.to_string(),
        }
    }
}
