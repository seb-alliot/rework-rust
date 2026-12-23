//! The saved views of Analytics: the tab, the period and the filters of a
//! moment, found again in one click. Private unless shared with the team.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{filters::SavedPayload, overview::Ask};
use crate::guild::analytics::saved_views;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::translated_texts::{text, text_with};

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
    /// `POST …`, and the view of the moment it sends with the name.
    writes: String,
    body: String,
}

#[derive(Serialize)]
struct Shown {
    name: String,
    href: String,
    /// « Shared », or « From the team » for someone else's.
    badge: Option<String>,
    /// `DELETE …` and its label, for one's own.
    removes: Option<String>,
    remove_label: String,
}

/// The menu, on the view `tab`. Empty when the bot didn't answer.
pub async fn load(ask: &Ask<'_>, tab: &str) -> SavedViews {
    let saved = read_answer::<Vec<Saved>>(saved_views::read(
        ask.visit.engine(),
        ask.visit.member.clone(),
    ))
    .await
    .unwrap_or_default();
    let address = format!("{}/analytics/views", ask.api);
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
                removes: view
                    .mine
                    .then(|| format!("DELETE {address}/{}", urlencoding::encode(&view.id))),
                remove_label: text_with("anx_views_delete", &[("name", &view.name)]),
            })
            .collect(),
        writes: format!("POST {address}"),
        body: json!({ "payload": ask.settings.saved(tab) }).to_string(),
    }
}
