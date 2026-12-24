//! The dialogs of the grades tab, each opened by its address: a grade, a pole,
//! the import of a Discord role, the clearance levels, a panel listing the staff.
mod grades_and_poles;
mod imports_and_levels;
mod panels;

use runique::prelude::*;

use super::roles::Known;
use crate::staff_management::{Asked, team::clearances::Level};
use grades_and_poles::{GradeForm, PoleForm, poles_of};
use imports_and_levels::{ImportForm, LevelsForm};
use pages_core::dashboard::shared::{
    discord::emojis::Emojis,
    forms::form_choices::Choice,
    writing::translated_texts::{text, text_with},
};
use panels::{Panel, PanelForm};

pub use imports_and_levels::Imported;
pub use panels::Panels;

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
