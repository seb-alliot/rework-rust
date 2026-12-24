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
mod naming_rules;
mod panel_buttons;
mod panel_questions;

use std::{
    hash::{DefaultHasher, Hash, Hasher},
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
use base::common::web::response::Failure;
pub use counters::{change_counter, new_counter, save_counter};
pub use generators::{change_generator, new_generator, save_generator};
pub use naming_rules::{change_naming_rule, config, put_all_rules, rule_keys, save_naming_rule};
use pages_core::dashboard::shared::{
    forms::htmx_forms::{is_from_htmx, refused},
    page::member_visit::render_page,
    writing::translated_texts::{Texts, text, texts},
};
pub use panel_buttons::{change_button, save_button, saved_panel, with_draft_buttons};
pub use panel_questions::{change_question, new_question, save_question};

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

/// The keys of rows that have no id: a print of what they hold. Two rows that hold
/// the same are told apart by their order, and either stands for the other.
pub fn keys(rows: &[Value]) -> Vec<String> {
    let prints = prints(rows);
    let keys = prints.iter().enumerate().map(|(at, print)| {
        let twins = prints[..at].iter().filter(|other| *other == print).count();
        match twins {
            0 => print.clone(),
            _ => format!("{print}-{twins}"),
        }
    });
    keys.collect()
}

fn prints(rows: &[Value]) -> Vec<String> {
    let prints = rows.iter().map(|row| {
        let mut hasher = DefaultHasher::new();
        row.to_string().hash(&mut hasher);
        format!("{:016x}", hasher.finish())
    });
    prints.collect()
}

/// The rows of `list`, none when it isn't one.
pub fn rows_in(list: &Value) -> Vec<Value> {
    list.as_array().cloned().unwrap_or_default()
}

/// Where the row `key` is among those whose keys are `keys`; `None` for a new one.
fn place_of_row(keys: &[String], key: &str) -> Result<Option<usize>, Failure> {
    if key.starts_with(NEW) {
        return Ok(None);
    }
    match keys.iter().position(|each| each == key) {
        Some(at) => Ok(Some(at)),
        None => Err(row_changed_meanwhile()),
    }
}

/// Someone changed or removed the row meanwhile.
fn row_changed_meanwhile() -> Failure {
    Failure::refused(StatusCode::CONFLICT, &text("api_err_tv_payload_invalid"))
}

/// The keys of rows that have an id.
fn ids(rows: &[Value]) -> Vec<String> {
    let ids = rows.iter().map(|row| row["id"].as_str());
    ids.map(|id| id.unwrap_or_default().to_string()).collect()
}

/// Puts `row` in `rows`, at the place `at` or at the end, and tells where it is. What
/// was saved and that the form doesn't hold stays.
fn put_row(rows: &mut Vec<Value>, at: Option<usize>, row: &Value) -> usize {
    let Some(at) = at else {
        rows.push(row.clone());
        return rows.len() - 1;
    };
    match (rows[at].as_object_mut(), row.as_object()) {
        (Some(saved), Some(sent)) => {
            saved.extend(
                sent.iter()
                    .map(|(name, value)| (name.clone(), value.clone())),
            );
        }
        _ => rows[at] = row.clone(),
    }
    at
}

/// Puts the new `row` where the page shows it, and tells where that is: `after` is the
/// key of the row before it, `FIRST` when it has none.
fn insert(rows: &mut Vec<Value>, keys: &[String], after: Option<&str>, row: &Value) -> usize {
    let at = match after {
        Some(FIRST) => 0,
        // At the end, should someone have removed that one meanwhile.
        after => {
            let before = keys.iter().position(|key| Some(key.as_str()) == after);
            before.map_or(rows.len(), |before| before + 1)
        }
    };
    rows.insert(at, row.clone());
    at
}

/// `up`, `down` or `delete`; `false` for anything else.
fn alter(rows: &mut Vec<Value>, at: usize, change: &str) -> bool {
    match change {
        "delete" => {
            rows.remove(at);
        }
        "up" if at > 0 => rows.swap(at, at - 1),
        "down" if at + 1 < rows.len() => rows.swap(at, at + 1),
        // Already the first or the last.
        "up" | "down" => {}
        _ => return false,
    }
    true
}

/// Does `change` to the row `key` of `rows`, whose keys are `keys`.
fn alter_at(
    rows: &mut Vec<Value>,
    keys: &[String],
    key: &str,
    change: &str,
) -> Result<(), Failure> {
    let at = keys
        .iter()
        .position(|each| each == key)
        .ok_or_else(row_changed_meanwhile)?;
    if alter(rows, at, change) {
        Ok(())
    } else {
        Err(Failure::Refused(StatusCode::NOT_FOUND, Value::Null))
    }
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
    text: Texts,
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
        text: texts(TEXTS),
    };
    render_page(request, template, None, "drawn", &drawn)
}

/// What a row can't be drawn without wasn't read.
pub fn unread() -> Failure {
    Failure::refused(StatusCode::BAD_GATEWAY, &text("cm_config_load_failed"))
}
