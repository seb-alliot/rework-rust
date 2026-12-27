//! The rows of the lists a member lengthens: each is a form of its own, which htmx
//! asks for (`GET …/new`), saves and removes. Those of the threads are saved as they
//! are changed too (`POST …/{row}/keep`), without being drawn again: `kept_rows.js`
//! reads what the server answers. A list is kept whole: a row is put in the
//! one that is saved, or in the draft of what isn't, and all of it is written again.
//! The journal, and the message on Discord, wait for what holds the list to be saved.
//! The naming rules, the buttons and their questions are changed while the list is held
//! (`guild/channels`); the counters and the generators go through the bot, which makes
//! channels for them on Discord.
mod counters;
mod generators;
mod kept_list;
mod naming_rules;
mod panel_buttons;
mod panel_questions;

use std::{
    ops::ControlFlow,
    time::{SystemTime, UNIX_EPOCH},
};

use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{
    texts::TEXTS,
    unsaved,
    writes::{in_path, sent_or_why},
};
use base_web::response::Failure;
pub use counters::{change_counter, new_counter, save_counter};
use dashboard_frame::visit::member_visit::render_page;
pub use generators::{change_generator, new_generator, save_generator};
use kept_list::{
    alter, alter_at, ids, insert, place_of_row, prints, put_row, row_changed_meanwhile,
};
pub use kept_list::{keys, rows_in};
pub use naming_rules::{change_naming_rule, config, put_all_rules, rule_keys, save_naming_rule};
pub use panel_buttons::{change_button, save_button, saved_panel, with_draft_buttons};
pub use panel_questions::{change_question, new_question, save_question};
use tools::{
    forms::htmx_forms::{is_from_htmx, refused},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

/// How the key of a row that isn't saved starts. The ids of the bot hold no dash.
const NEW: &str = "new-";
/// Said by `kept_rows.js` of a new row that comes first. No key is that.
const FIRST: &str = "-";

/// What a row is drawn with, whatever it holds.
#[derive(Clone, Debug, Default, Serialize)]
pub struct RowState {
    /// Ends the ids of its fields.
    key: String,
    /// Where it is saved, and what its buttons add to.
    address: String,
    is_new: bool,
    /// Why it wasn't saved.
    refusal: Option<String>,
}

impl RowState {
    /// The row `key` of the list at the address `list`.
    pub fn of(list: &str, key: &str) -> Self {
        Self {
            key: key.to_string(),
            address: format!("{list}/{key}"),
            is_new: key.starts_with(NEW),
            refusal: None,
        }
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    /// One that is being added: several may be, each with its own ids.
    pub fn added(list: &str) -> Self {
        Self::of(list, &added_key())
    }
}

fn added_key() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |since| since.as_micros());
    format!("{NEW}{now}")
}

/// The row to draw.
pub enum Which {
    New,
    /// The one saved at this place.
    At(usize),
    /// The one sent, refused.
    Sent(Value, RowState),
}

/// Reads the row sent as the form `name`, with why it is refused, if it is.
async fn sent_row<T: RuniqueForm>(
    request: &Page,
    name: &'static str,
    body: fn(&T) -> Value,
) -> (String, Value, Result<(), Failure>) {
    let (row, done) = match sent_or_why::<T>(request, name).await {
        Ok(form) => (body(&form), Ok(())),
        Err((form, failure)) => (body(&form), Err(failure)),
    };
    (in_path(request, "row"), row, done)
}

/// What asked for a row to be saved.
#[derive(Clone, Copy, PartialEq)]
enum Asker {
    /// Its button: the page says it is saved.
    Button,
    /// A change of one of its fields: the page says nothing.
    Change,
}

/// What a row answers once it is saved: `None` when it has to be drawn, for the page
/// to read where it now is.
fn kept_as_it_is(asker: Asker, is_done: bool, has_same_key: bool) -> Option<Response> {
    let is_enough = asker == Asker::Change && is_done && has_same_key;
    is_enough.then(|| StatusCode::NO_CONTENT.into_response())
}

/// What to draw once `row` is `done`. Without htmx, the page is opened again at `back`.
async fn settled(
    request: &Page,
    back: &str,
    state: RowState,
    row: Value,
    done: Result<usize, Failure>,
) -> ControlFlow<Response, Which> {
    if !is_from_htmx(&request.headers) {
        return ControlFlow::Break(match done {
            Ok(_) => Redirect::to(back).into_response(),
            Err(failure) => refused(request, failure, back).await,
        });
    }
    match done {
        Ok(at) => ControlFlow::Continue(Which::At(at)),
        Err(failure) => {
            let why = match &failure {
                Failure::Refused(_, said) => said["error"].as_str().map(str::to_string),
                _ => None,
            };
            match why {
                // A page whose token is too old: no field says it.
                Some(why) if why.is_empty() => ControlFlow::Break(
                    Failure::refused(StatusCode::FORBIDDEN, &text("save_failed")).into_response(),
                ),
                Some(why) => ControlFlow::Continue(Which::Sent(
                    row,
                    RowState {
                        refusal: Some(why),
                        ..state
                    },
                )),
                None => ControlFlow::Break(failure.into_response()),
            }
        }
    }
}

/// What the template of a row reads, as `drawn`: the row, and what it offers.
#[derive(Serialize)]
struct Drawn<R, A, F> {
    row: R,
    around: A,
    form: F,
    unsaved: String,
    text: &'static Texts,
}

/// `row`, alone, drawn by `template`; `form` is the one it is sent as.
fn draw(
    request: Page,
    template: &str,
    form: impl Serialize,
    (row, around): (impl Serialize, impl Serialize),
) -> Response {
    let drawn = Drawn {
        row,
        around,
        form,
        unsaved: unsaved(),
        text: kept_texts(TEXTS),
    };
    render_page(request, template, None, "drawn", &drawn)
}

/// What a row can't be drawn without wasn't read.
pub fn unread() -> Failure {
    Failure::refused(StatusCode::BAD_GATEWAY, &text("cm_config_load_failed"))
}
