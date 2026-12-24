//! The studio of a tournament: what it is on one side, its format on the other,
//! with the board it gives. The format is drawn here again after each change
//! (`studio_format`, asked by `tournament_studio.js`): what the member is doing
//! travels with it, nothing is saved before the button.
mod advice;
mod details;
mod drawing;
mod editor;
mod format_texts;
mod phases;
mod sample_board;
mod schema;
mod settings;
mod state;

use chrono_tz::Tz;
use runique::{
    axum::extract::rejection::QueryRejection,
    prelude::{serde_json, *},
};

use super::{answer::Detail, detail_of};
use advice::{plays, short_range};
use base::common::web::response::Failure;
use details::Details;
use drawing::{FormatPicture, USUAL_SAMPLES, preview_players};
use pages_core::dashboard::shared::{
    forms::form_choices::Choice,
    page::member_visit::Visit,
    writing::translated_texts::{Texts, text, texts},
};
use phases::{MOST_PHASES, MOST_SAMPLES};
use state::State;

pub use format_texts::FORMAT_TEXTS;
pub use phases::next_power_of_two;

const TEMPLATE: &str = "pages/dashboard/community/tournament_format.html";

/// As `components/tournaments/studio.html` takes it.
#[derive(Serialize)]
pub struct Studio {
    title: String,
    /// The one being changed.
    subtitle: String,
    is_started: bool,
    close: String,
    details: Details,
    /// Where the format is drawn again.
    draws_at: String,
    format: FormatPicture,
}

/// What the studio starts from.
pub struct Start<'a> {
    /// `None` for a new one.
    pub saved: Option<&'a Detail>,
    pub channels: Vec<Choice>,
    pub roles: Vec<Choice>,
    pub address: &'a str,
    pub zone: Tz,
}

impl Studio {
    pub fn of(start: Start) -> Self {
        let saved = start.saved.map(|detail| &detail.tournament);
        let (close, draws_at) = match saved {
            Some(saved) => (
                format!("{}?t={}", start.address, saved.id),
                format!("{}/studio?edit={}", start.address, saved.id),
            ),
            None => (
                start.address.to_owned(),
                format!("{}/studio", start.address),
            ),
        };
        let state = State::starting(saved);
        Self {
            title: text(if saved.is_some() {
                "trn_edit_title"
            } else {
                "trn_create_title"
            }),
            subtitle: saved.map(|saved| saved.title.clone()).unwrap_or_default(),
            is_started: saved.is_some_and(|saved| saved.status.has_started()),
            draws_at,
            format: FormatPicture::of(&state, start.saved, start.zone),
            details: Details::of(
                saved,
                start.channels,
                start.roles,
                start.address,
                &start.zone,
            ),
            close,
        }
    }
}

#[derive(Deserialize)]
pub struct Changed {
    /// The tournament being changed, if it is saved.
    edit: Option<String>,
    /// In JSON.
    state: String,
    /// What the member just did, besides writing in a field.
    step: Option<String>,
}

#[derive(Serialize)]
struct FormatPage {
    format: FormatPicture,
    text: Texts,
}

/// `/dashboard/{guild_id}/tournaments/studio`: the format, after a change.
pub async fn studio_format(
    Extension(engine): Extension<AEngine>,
    changed: Result<Query<Changed>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let refused = |status: StatusCode| Ok(status.into_response());
    if !visit.member.access.can_manage_settings() {
        return refused(StatusCode::FORBIDDEN);
    }
    let Ok(Query(changed)) = changed else {
        return refused(StatusCode::BAD_REQUEST);
    };
    let Ok(mut state) = serde_json::from_str::<State>(&changed.state) else {
        return refused(StatusCode::BAD_REQUEST);
    };
    let saved = match changed.edit.as_deref() {
        None => None,
        Some(id) if !super::is_id(id) => return refused(StatusCode::BAD_REQUEST),
        // Its players and its matches picked by hand: without them, saving would
        // lose the latter.
        Some(id) => match detail_of(&visit, id).await {
            Some(detail) => Some(detail),
            None => return refused(StatusCode::BAD_GATEWAY),
        },
    };
    state.take_care();
    if let Some(step) = &changed.step {
        let players = preview_players(&state, saved.as_ref()).len() as i64;
        state.follow(step, players);
    }
    let zone = visit.timezone(&engine).await?;
    let page = FormatPage {
        format: FormatPicture::of(&state, saved.as_ref(), zone),
        text: texts(FORMAT_TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "drawn", &page).await)
}

/// Whether enough have registered to be shown.
fn shows_registered(saved: Option<&Detail>) -> bool {
    saved.is_some_and(|detail| detail.entrants.len() >= 2)
}
