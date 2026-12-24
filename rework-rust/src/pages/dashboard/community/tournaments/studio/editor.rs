//! The form that changes a phase.
use runique::prelude::*;

use super::drawing::Drawing;
use crate::{
    answer::PhaseKind,
    labels::{kind_of, text_of},
    studio::settings::{Setting, own_settings},
};
use pages_core::dashboard::shared::writing::translated_texts::text;

/// Every setting of the phase shown.
#[derive(Serialize)]
pub(super) struct Editor {
    kind_title: String,
    pub(super) title: String,
    index: usize,
    kinds: Vec<KindChoice>,
    pub(super) name: Setting,
    pub(super) source: Vec<Setting>,
    source_hint: String,
    settings: Vec<Setting>,
    remove: Option<String>,
}

#[derive(Serialize)]
struct KindChoice {
    id: &'static str,
    label: String,
    hint: String,
    icon: &'static str,
    is_picked: bool,
}

impl Drawing<'_> {
    pub(super) fn editor(&self, index: usize) -> Editor {
        let phase = &self.state.phases[index].phase;
        let number = index as i64 + 1;
        let titled = |name: &str| text_of(name, &[("number", number)]);
        let sources: Vec<_> = (0..index).map(|from| (from, self.name(from))).collect();
        let locked = |settings: Vec<Setting>| -> Vec<Setting> {
            settings
                .into_iter()
                .map(|setting| setting.locked(self.is_started))
                .collect()
        };
        Editor {
            kind_title: titled("trn_studio_kind_heading"),
            title: titled("trn_studio_settings_heading"),
            index,
            kinds: PhaseKind::ALL
                .into_iter()
                .map(|kind| {
                    let (label, hint, icon) = kind_of(kind);
                    KindChoice {
                        id: kind.id(),
                        label: text(label),
                        hint: text(hint),
                        icon,
                        is_picked: kind == phase.kind,
                    }
                })
                .collect(),
            name: Setting::name(index, &phase.name),
            source: locked(vec![
                Setting::source(index, self.phases[index].source.phase, sources),
                Setting::source_first(index, phase.source.first),
                Setting::source_last(index, text("trn_studio_source_last"), phase.source.last),
            ]),
            source_hint: text_of(
                "trn_studio_source_hint",
                &[("count", self.flow.phases[index].plays)],
            ),
            settings: locked(own_settings(phase, index, false)),
            remove: (!self.is_started && self.phases.len() > 1).then(|| titled("trn_phase_remove")),
        }
    }
}
