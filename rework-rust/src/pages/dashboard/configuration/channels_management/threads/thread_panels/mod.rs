//! The messages whose buttons open a thread: one form for a panel, whose buttons
//! have a form of their own. The address says which one is edited (`?panel=`).
mod edited;
mod panel_buttons;
mod saved;

use runique::prelude::*;

use super::auto_threads::{Addresses, Picker, draft_options, listed};
use crate::Asked;
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use edited::Edited;
use guild_channels::threads::{
    thread_drafts::{self, Draft, Making},
    thread_panels::{buttons, overview},
};
use guild_core::access::Own;
use saved::{Answer, Button, Panel};
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::{SelectOption, channel_name, with_missing_choices},
    writing::translated_texts::text_with,
};

pub use panel_buttons::{
    Shown, buttons_address, one_button, one_question, questions_address, usual_button,
};

#[derive(Serialize)]
pub struct ThreadPanels {
    /// Where a new one is started, unless too many already are.
    new: String,
    is_full: bool,
    picker: Picker,
    /// `None` when the server has none yet.
    edited: Option<Edited>,
}

pub async fn load(visit: &Visit, here: &str, asked: &Asked) -> Option<ThreadPanels> {
    let Extension(engine) = visit.engine();
    let (answer, channels, roles, drafts, added) = tokio::join!(
        read_answer::<Answer>(overview::read(visit.engine(), Own(visit.member.clone()))),
        server_choices::text_channels(visit),
        server_choices::roles(visit),
        thread_drafts::all_drafts(&engine, &visit.member, Making::Panel),
        thread_drafts::all_drafts(&engine, &visit.member, Making::Button),
    );
    let Answer { panels, forums } = answer?;
    let drafts = drafts.ok()?.into_iter().filter_map(Panel::drafted);
    let drafts: Vec<Panel> = drafts.collect();
    // Those of a panel that was removed would hold a place nobody sees.
    let (added, lost): (Vec<Draft>, Vec<Draft>) = added
        .ok()?
        .into_iter()
        .partition(|draft| panels.iter().any(|panel| panel.id == draft.panel_id));
    for draft in lost {
        let forgotten = thread_drafts::forget(&engine, &visit.member, Making::Button, &draft.id);
        forgotten.await.ok()?;
    }
    let has_all_drafts = added.len() >= thread_drafts::MOST;
    let listed_ones = || panels.iter().chain(&drafts);
    let saved: Vec<_> = listed_ones()
        .flat_map(|panel| [&panel.channel_id, &panel.log_channel_id])
        .collect();
    let channels = with_missing_choices(channels.unwrap_or_default(), &saved, "");
    // The last one started comes back first, unless another one is asked for.
    let mut edited = listed_ones()
        .find(|panel| panel.id == asked.panel)
        .or(drafts.last())
        .or(panels.first())
        .cloned();
    let mut has_changed_rows = false;
    if let Some(panel) = edited.as_mut().filter(|panel| !panel.is_draft) {
        let id = panel.id.as_deref().unwrap_or_default();
        has_changed_rows = buttons::have_changed(&engine, &visit.member, id)
            .await
            .ok()?;
        let added = added.into_iter().filter(|draft| draft.panel_id == panel.id);
        for draft in added {
            let ids = panel.buttons.iter().map(|button| button.id.clone());
            let at = draft.place_among(&ids.collect::<Vec<_>>());
            let new = draft.rows.into_iter().map(Button::drafted);
            panel.buttons.splice(at..at, new);
        }
    }
    let at = Addresses {
        here,
        name: "panel",
        other: ("config", asked.config.as_deref()),
    };
    let mut options: Vec<SelectOption> = panels
        .iter()
        .map(|panel| SelectOption {
            value: panel.id.clone().unwrap_or_default(),
            label: listed(&panel.channel_id, &panel.name, panel.enabled, &channels),
            picked: edited.as_ref().is_some_and(|edited| edited.id == panel.id),
        })
        .collect();
    let named = drafts.iter().map(|draft| (&draft.id, &draft.name));
    let shown = edited.as_ref().and_then(|edited| edited.id.as_deref());
    options.extend(draft_options("tp_new_panel", named, shown));
    Some(ThreadPanels {
        is_full: drafts.len() >= thread_drafts::MOST,
        new: at.start(
            "panels",
            edited
                .as_ref()
                .and_then(|edited| edited.channel_id.as_deref()),
        ),
        picker: at.picker(options),
        edited: edited.map(|edited| Edited {
            has_all_drafts: has_all_drafts && !edited.is_draft,
            has_changed_rows,
            ..Edited::of(edited, forums, channels, roles.unwrap_or_default(), &at)
        }),
    })
}

/// What to say once the panel `id` is published.
pub async fn published(visit: &Visit, id: &str) -> String {
    let (answer, channels) = tokio::join!(
        read_answer::<Answer>(overview::read(visit.engine(), Own(visit.member.clone()))),
        server_choices::text_channels(visit),
    );
    let mut panels = answer.map(|answer| answer.panels).into_iter().flatten();
    let channel = panels
        .find(|panel| panel.id.as_deref() == Some(id))
        .and_then(|panel| panel.channel_id)
        .map(|id| channel_name(&id, &channels.unwrap_or_default()))
        .unwrap_or_default();
    text_with("tp_published", &[("channel", &channel)])
}
