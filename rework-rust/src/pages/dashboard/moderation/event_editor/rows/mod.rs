//! The questions of a quiz and the challenges of a CTF: each one is a form of its
//! own, added, saved and deleted alone. Kept here, in the database: Discord only
//! shows them once the event is played.
mod challenges;
mod questions;

use runique::{http::request::Request as Page, prelude::*};

use super::{address_of, texts};
use base_database::db::short_id;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{Visit, render_page};
use tools::{
    forms::htmx_forms::{is_from_htmx, refused},
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

pub use challenges::{ChallengeRow, delete_challenge, new_challenge, save_challenge};
pub(super) use questions::draw_questions;
pub use questions::{QuestionRow, delete_question, new_option, new_question, save_question};

/// Where a row is sent.
#[derive(Serialize)]
struct Place {
    /// What tells its fields from those of the others.
    key: String,
    action: String,
    /// `None` for one never saved: it is only taken off the page.
    delete: Option<String>,
    /// One more option in a question.
    options: String,
    /// The event is under way: none is added nor taken off.
    is_live: bool,
}

impl Place {
    /// `list`: `questions` or `challenges`; `id`: `None` for a new one.
    fn of(editor: &str, list: &str, id: Option<&str>, is_live: bool) -> Self {
        let options = format!("{editor}/questions/option");
        let Some(id) = id else {
            return Self {
                options,
                key: format!("new-{}", short_id()),
                action: format!("{editor}/{list}"),
                delete: None,
                is_live,
            };
        };
        let action = format!("{editor}/{list}/{}", runique::urlencoding::encode(id));
        Self {
            key: id.to_string(),
            delete: Some(format!("{action}/delete")),
            action,
            options,
            is_live,
        }
    }
}

/// What the templates of a row alone read.
#[derive(Serialize)]
struct Shown<Row: Serialize> {
    row: Row,
    text: &'static Texts,
}

fn draw<Row: Serialize>(request: Page, template: &str, row: Row) -> Response {
    let shown = Shown {
        row,
        text: kept_texts(texts::TEXTS),
    };
    render_page(request, template, None, "shown", &shown)
}

/// Nothing: it takes the place of the row.
async fn taken_off(
    visit: &Visit,
    request: &Page,
    event_id: &str,
    removed: Result<(), Failure>,
) -> Response {
    let editor = address_of(visit.guild_id(), event_id);
    match removed {
        Err(why) => refused(request, why, &editor).await,
        Ok(()) if is_from_htmx(&request.headers) => StatusCode::OK.into_response(),
        Ok(()) => Redirect::to(&editor).into_response(),
    }
}
