//! The Discord messages that say which positions are open.
use runique::prelude::*;

use super::cards::Form;
use pages_core::dashboard::shared::{
    forms::form_choices::{Choice, channel_name, with_missing_choices},
    writing::translated_texts::text_with,
};

/// `/recruitment/panels`, closed to who doesn't recruit.
#[derive(Deserialize)]
pub struct Panels {
    panels: Vec<Panel>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Panel {
    id: String,
    title: String,
    channel_id: String,
    form_ids: Vec<String>,
}

/// As `components/custom_forms/panels.html` takes it.
#[derive(Serialize)]
pub struct PanelList {
    has_forms: bool,
    new: Draft,
    panels: Vec<ShownPanel>,
}

#[derive(Serialize)]
struct ShownPanel {
    id: String,
    title: String,
    detail: String,
    draft: Draft,
}

#[derive(Serialize)]
struct Draft {
    channel_id: String,
    channels: Vec<Choice>,
    form_ids: Vec<String>,
    /// Those of the message first, in its order.
    forms: Vec<Choice>,
}

impl PanelList {
    pub fn of(answer: Option<Panels>, forms: &[Form], channels: Vec<Choice>) -> Self {
        let recruiting: Vec<Choice> = forms
            .iter()
            .filter(|form| form.is_recruitment)
            .map(|form| Choice {
                id: form.id.clone(),
                name: form.name.clone(),
            })
            .collect();
        let panels = answer.map(|answer| answer.panels).unwrap_or_default();
        Self {
            has_forms: !recruiting.is_empty(),
            panels: panels
                .into_iter()
                .map(|panel| ShownPanel {
                    detail: format!(
                        "{} · {}",
                        channel_name(&panel.channel_id, &channels),
                        text_with(
                            "rpan_count",
                            &[("count", &panel.form_ids.len().to_string())]
                        )
                    ),
                    draft: Draft {
                        channels: with_missing_choices(
                            channels.clone(),
                            &[&Some(panel.channel_id.clone())],
                            "#",
                        ),
                        channel_id: panel.channel_id,
                        forms: ordered(&recruiting, &panel.form_ids),
                        form_ids: panel.form_ids,
                    },
                    id: panel.id,
                    title: panel.title,
                })
                .collect(),
            new: Draft {
                channel_id: String::new(),
                channels,
                form_ids: recruiting.iter().map(|form| form.id.clone()).collect(),
                forms: recruiting,
            },
        }
    }
}

fn ordered(forms: &[Choice], first: &[String]) -> Vec<Choice> {
    let mut forms = forms.to_vec();
    forms.sort_by_key(|form| {
        first
            .iter()
            .position(|id| *id == form.id)
            .unwrap_or(first.len())
    });
    forms
}
