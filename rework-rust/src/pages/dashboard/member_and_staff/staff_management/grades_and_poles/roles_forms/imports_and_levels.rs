//! The import of a Discord role, and the clearance levels.
use runique::prelude::{serde_json::Value, *};

use super::grades_and_poles::GREY;
use crate::staff_management::{grades_and_poles::roles::Known, team::clearances::Level};
use pages_core::dashboard::shared::{
    forms::form_choices::Color,
    writing::translated_texts::{text, text_with},
};

/// What an import did: who got the grade, who had it already, and both.
#[derive(Clone, Copy, Serialize)]
pub struct Imported {
    pub(super) imported: i64,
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
pub(super) struct ImportForm {
    pub(super) title: String,
    /// Where it is sent.
    pub(super) address: String,
    pub(super) role: String,
    pub(super) grade: String,
    pub(super) grades: Vec<String>,
    /// Once it is done, in place of its fields.
    pub(super) imported: Option<Imported>,
    pub(super) closes_to: String,
}

#[derive(Serialize)]
pub(super) struct LevelsForm {
    pub(super) levels: Vec<ShownLevel>,
    form_title: String,
    submit: String,
    /// Where it is sent.
    address: String,
    pub(super) name: String,
    pub(super) color: Color,
    rank: String,
    /// Back to a new level, while one is edited.
    cancel: Option<String>,
    closes_to: String,
}

#[derive(Serialize)]
pub(super) struct ShownLevel {
    pub(super) name: String,
    pub(super) color: String,
    rank: String,
    edit: String,
    edit_label: String,
    delete: String,
    delete_label: String,
    confirms: String,
}

impl LevelsForm {
    pub(super) fn of(known: &Known, levels: &[Level], edited: &str, closes_to: &str) -> Self {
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
