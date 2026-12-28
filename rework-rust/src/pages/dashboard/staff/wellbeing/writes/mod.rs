//! What is written from the page of the cell. The bot does what a member, a channel or
//! its own memory has to hear of; the rest is written here. Each of them checks by itself
//! who may write, seals the texts and keeps the journal.
mod accesses;
mod board_steps;
mod cases;
mod help_resources;
mod network;
mod own_words;
mod people;
mod printed_copy;

use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success,
};

use super::PATH;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use tools::{
    forms::htmx_forms::{is_from_htmx, leaving_for, refused, telling_script},
    page::page_links::link_to,
    writing::translated_texts::text,
};

pub use accesses::{
    ask_access, cancel_dissolution, confirm_accesses, decide_access, end_access, save_settings,
};
pub use board_steps::{add_step, remove_step, rename_step};
pub use cases::{
    act_on_case, add_case_document, add_case_note, add_case_task, answer_reporter, apply_case_plan,
    change_case, correct_case_note, give_to_network, open_new_case, remove_case_document,
    remove_case_task, tick_case_task,
};
pub use help_resources::{post_panel, save_resources};
pub use network::{add_network_note, dismiss_signal};
pub use own_words::{import_words, save_words, use_usual_steps};
pub use people::{add_person_note, delete_person_note, extend_person_note, tag_person};
pub use printed_copy::print_case;

/// What a write tells the scripts of the page, which read again what it changed.
struct Told {
    said: Option<String>,
    event: &'static str,
    detail: Value,
}

impl Told {
    /// The case the write answered, as its line and its card show it.
    fn case_changed(mut answer: Value, said: Option<&str>) -> Self {
        let mut told = |name: &str| {
            let item = answer.get_mut("item");
            let value = item.and_then(|item| item.get_mut(name));
            value.map(Value::take).unwrap_or_default()
        };
        Self {
            said: said.map(text),
            event: "wb:case-changed",
            detail: json!({
                "id": told("id"),
                "status": told("status"),
                "stage": told("stage"),
                "updatedAt": told("updatedAt"),
                "reviewAt": told("reviewAt"),
                "source": told("source"),
                "assigneeId": told("assigneeId"),
            }),
        }
    }

    fn person_changed(id: &str, said: Option<&str>) -> Self {
        Self {
            said: said.map(text),
            event: "wb:person-changed",
            detail: json!({ "id": id }),
        }
    }
}

fn here(visit: &Visit) -> String {
    link_to(visit.guild_id(), PATH)
}

/// Nothing to swap: the scripts hear of what was done.
async fn told(visit: &Visit, request: &Page, done: Result<Told, Failure>) -> Response {
    let here = here(visit);
    let told = match done {
        Ok(told) => told,
        Err(failure) => return refused(request, failure, &here).await,
    };
    if !is_from_htmx(&request.headers) {
        if let Some(said) = told.said {
            success!(request.notices => said);
        }
        return leaving_for(request, &here);
    }
    let nothing = StatusCode::NO_CONTENT.into_response();
    telling_script(nothing, told.said.as_deref(), told.event, &told.detail)
}

/// The refusal in the words of the page instead of the reason.
fn refusal_with_text(failure: Failure, key: &str) -> Failure {
    match failure {
        Failure::Refused(status, ref said) => {
            Failure::refused_with(status, &text(key), said["code"].as_str())
        }
        failure => failure,
    }
}
