//! The panels that list the staff.
use runique::prelude::*;

use crate::staff_management::grades_and_poles::roles::Known;
use guild_staff::organisation::list_panels;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer, forms::form_choices::Choice,
    writing::translated_texts::text,
};

/// `/staff/list-panels`.
#[derive(Deserialize)]
struct PanelsAnswer {
    panels: Vec<Panel>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Panel {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) channel_id: String,
    pub(super) hierarchy_id: Option<String>,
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
pub(super) struct PanelForm {
    pub(super) title: String,
    /// Where it is sent.
    pub(super) address: String,
    pub(super) name: String,
    pub(super) channel: String,
    pub(super) pole: String,
    pub(super) poles: Vec<Choice>,
    pub(super) closes_to: String,
}

impl Panels {
    pub async fn ask(
        visit: &pages_core::dashboard::shared::page::member_visit::Visit,
    ) -> Vec<Panel> {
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
