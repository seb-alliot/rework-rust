//! The saved views of Analytics: the tab, the period and the filters of a
//! moment, found again in one click. Private unless shared with the team.
use runique::prelude::{serde_json, *};

use guild_analytics::kept::saved_views;
use server_analytics_frame::{filters::SavedPayload, overview::Ask};
use tools::{
    answers::route_answers::read_answer,
    writing::translated_texts::{text, text_with},
};

/// One of `/analytics/views`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    id: String,
    name: String,
    payload: SavedPayload,
    #[serde(default)]
    shared: bool,
    #[serde(default)]
    mine: bool,
}

/// What the menu of `components/analytics/saved_views.html` shows.
#[derive(Serialize)]
pub struct SavedViews {
    views: Vec<Shown>,
    count: usize,
    /// Where the view of the moment, `payload`, is saved under a name.
    save_to: String,
    payload: String,
}

#[derive(Serialize)]
struct Shown {
    name: String,
    href: String,
    /// « Shared », or « From the team » for someone else's.
    badge: Option<String>,
    /// Where to remove it and its label, for one's own.
    removes: Option<String>,
    remove_label: String,
}

/// The menu, on the view `tab`. Empty when it couldn't be read.
pub async fn load(ask: &Ask<'_>, tab: &str) -> SavedViews {
    let saved = read_answer::<Vec<Saved>>(saved_views::read(
        ask.visit.engine(),
        ask.visit.member.clone(),
    ))
    .await
    .unwrap_or_default();
    let address = format!("{}/views", ask.here);
    SavedViews {
        count: saved.len(),
        views: saved
            .iter()
            .map(|view| Shown {
                name: view.name.clone(),
                href: ask.settings.href_of(&view.payload),
                badge: view.shared.then(|| {
                    text(if view.mine {
                        "anx_views_shared"
                    } else {
                        "anx_views_from_team"
                    })
                }),
                removes: view.mine.then(|| {
                    format!(
                        "{address}/{}/delete",
                        runique::urlencoding::encode(&view.id)
                    )
                }),
                remove_label: text_with("anx_views_delete", &[("name", &view.name)]),
            })
            .collect(),
        save_to: format!("{address}/save"),
        payload: serde_json::to_string(&ask.settings.saved(tab)).unwrap_or_default(),
    }
}
