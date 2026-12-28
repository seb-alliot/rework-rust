//! The forms htmx sends: what the pages answer them. Their other half is
//! `static/js/shared/forms/swapped_forms.js`.
use std::{collections::BTreeMap, fmt::Write};

use runique::{error, http::request::Request as Page, prelude::*};

use crate::writing::translated_texts::text;
use base_web::response::Failure;
use form_shared::ActionForm;
pub use form_shared::why_refused;

/// The names of the events the page's scripts listen to.
const FEEDBACK: &str = "kotbo:feedback";
const SAYS: &str = "kotbo:says";
const ASKS: &str = "kotbo:asks";

/// What the header of an answer tells the scripts, by name of event.
type Events<'a> = BTreeMap<&'a str, Detail<'a>>;

#[derive(Serialize)]
#[serde(untagged)]
enum Detail<'a> {
    Said {
        text: &'a str,
        tone: &'a str,
    },
    Asked {
        picked: &'a str,
        details: &'a str,
        confirms: &'a str,
    },
    Free(&'a serde_json::Value),
}

/// Whether htmx asks: it takes the form alone, where the browser takes a page.
pub fn is_from_htmx(headers: &HeaderMap) -> bool {
    headers.contains_key("hx-request")
}

/// `fragment`, the form as it is once saved. The page then says the
/// `data-saved` of the form that was sent.
pub fn saved_form(mut fragment: Response) -> Response {
    fragment
        .headers_mut()
        .insert("hx-trigger", HeaderValue::from_static("kotbo:saved"));
    fragment
}

/// `fragment`, with something to say that the page couldn't hold beforehand.
pub fn with_failure_message(fragment: Response, said: &str) -> Response {
    with_message(fragment, said, "success")
}

/// The same for what was saved, but didn't go through as asked.
pub fn saying_failed(fragment: Response, said: &str) -> Response {
    with_message(fragment, said, "error")
}

/// The same for what is neither done nor refused.
pub fn saying_for_information(fragment: Response, said: &str) -> Response {
    with_message(fragment, said, "info")
}

/// The same for what went through in part.
pub fn saying_partly(fragment: Response, said: &str) -> Response {
    with_message(fragment, said, "warning")
}

/// `fragment`, with `said` written on the page, where its `[data-feedback]` is, and up
/// to three `notifications` beside it: `static/components/feedback/page_feedback.js`.
pub fn telling_in_page(mut fragment: Response, said: &str, notifications: &[String]) -> Response {
    let tone = "success";
    let mut told = Events::from([(FEEDBACK, Detail::Said { text: said, tone })]);
    if let Some(text) = notifications.first() {
        told.insert(SAYS, Detail::Said { text, tone });
    }
    tell("hx-trigger", &mut fragment, &told);
    // One header holds one event of a name: the next ones follow the swap.
    let later = ["hx-trigger-after-swap", "hx-trigger-after-settle"];
    let others = later.into_iter().zip(notifications.iter().skip(1));
    others.fold(fragment, |fragment, (when, text)| {
        with_message_when(when, fragment, text, "success")
    })
}

/// The same for what was saved, but didn't go through as asked.
pub fn telling_failure_in_page(mut fragment: Response, said: &str) -> Response {
    let tone = "error";
    let told = Events::from([(FEEDBACK, Detail::Said { text: said, tone })]);
    tell("hx-trigger", &mut fragment, &told);
    fragment
}

/// `fragment`, which already says something, with this for information beside it: the
/// header of the first can't hold both.
pub fn saying_also_for_information(fragment: Response, said: &str) -> Response {
    with_message_when("hx-trigger-after-swap", fragment, said, "info")
}

/// The same for what went through in part.
pub fn saying_also_partly(fragment: Response, said: &str) -> Response {
    with_message_when("hx-trigger-after-swap", fragment, said, "warning")
}

/// `fragment`, with what to say if anything, and `event` for a script of the page, which
/// reads `detail`.
pub fn telling_script(
    mut fragment: Response,
    said: Option<&str>,
    event: &str,
    detail: &serde_json::Value,
) -> Response {
    let mut told = Events::from([(event, Detail::Free(detail))]);
    if let Some(text) = said {
        let tone = "success";
        told.insert(SAYS, Detail::Said { text, tone });
    }
    tell("hx-trigger", &mut fragment, &told);
    fragment
}

fn with_message(fragment: Response, said: &str, tone: &str) -> Response {
    with_message_when("hx-trigger", fragment, said, tone)
}

fn with_message_when(
    when: &'static str,
    mut fragment: Response,
    said: &str,
    tone: &str,
) -> Response {
    let told = Events::from([(SAYS, Detail::Said { text: said, tone })]);
    tell(when, &mut fragment, &told);
    fragment
}

/// Writes `told` in the header `when` of `answer`.
fn tell(when: &'static str, answer: &mut Response, told: &Events<'_>) {
    let json = serde_json::to_string(told).ok();
    if let Some(header) = json.and_then(|json| in_header(&json)) {
        answer.headers_mut().insert(when, header);
    }
}

/// `json` as a header, which holds no accent: JSON has another way to write them.
fn in_header(json: &str) -> Option<HeaderValue> {
    let mut header = String::with_capacity(json.len());
    for letter in json.encode_utf16() {
        match u8::try_from(letter) {
            Ok(letter) if letter.is_ascii() => header.push(char::from(letter)),
            _ => write!(header, "\\u{letter:04x}").ok()?,
        }
    }
    HeaderValue::from_str(&header).ok()
}

/// Nothing is changed yet: the button `picked` of the form that was sent has a
/// question to ask first, whose end is `details`. `kotbo:asks` tells its script.
pub fn asking(picked: &str, details: &str, confirms: &str) -> Response {
    let asked = Detail::Asked {
        picked,
        details,
        confirms,
    };
    let mut response = StatusCode::NO_CONTENT.into_response();
    tell("hx-trigger", &mut response, &Events::from([(ASKS, asked)]));
    response
}

/// `fragment`, which shows the page as it is at `address`: the browser says so
/// too, instead of the address that opened what is now written.
pub fn moved_to(mut fragment: Response, address: &str) -> Response {
    if let Ok(address) = HeaderValue::from_str(address) {
        fragment.headers_mut().insert("hx-replace-url", address);
    }
    fragment
}

/// Opens the page at `address`, of the dashboard or not.
pub fn leaving_for(request: &Page, address: &str) -> Response {
    if !is_from_htmx(&request.headers) {
        return Redirect::to(address).into_response();
    }
    let mut response = StatusCode::NO_CONTENT.into_response();
    if let Ok(address) = HeaderValue::from_str(address) {
        response.headers_mut().insert("hx-redirect", address);
    }
    response
}

/// What a button of a page answers when it is refused: the page stays as it is,
/// and says why. Sent without htmx, it is opened again at `back`.
pub async fn refused(request: &Page, failure: Failure, back: &str) -> Response {
    let why = match &failure {
        Failure::Refused(_, said) => said.get("error").and_then(|why| why.as_str()),
        _ => None,
    };
    match why {
        Some(why) if !is_from_htmx(&request.headers) => {
            error!(request.notices => why);
            Redirect::to(back).into_response()
        }
        _ => failure.into_response(),
    }
}

/// Refuses what a button sent otherwise than with the form of its page: the
/// component `action_form`, whose token Runique checks.
pub async fn check_action(request: &Page) -> Result<(), Failure> {
    let form = request.form::<ActionForm>(ActionForm::NAME);
    match ValidationForm::try_form(form, request).await {
        Ok(_) => Ok(()),
        Err(_) => Err(without_token()),
    }
}

/// The same for a form with fields that isn't a Runique one, or for a button that
/// sends the form of something else. A Runique form checks its token by itself.
pub fn check_token(request: &Page) -> Result<(), Failure> {
    if request.prisme.csrf_valid {
        return Ok(());
    }
    Err(without_token())
}

fn without_token() -> Failure {
    Failure::refused(StatusCode::FORBIDDEN, &text("save_failed"))
}

/// Tells `forms` that the row its `save` changes is the one of the server
/// `guild_id`, whose key is the column `guild_id`.
///
/// `save` looks for the key in the address, under `{<form name>_guild_id}`. The
/// address calls it `{guild_id}`, the name the access gate reads: the server
/// given here is the one the member was let in.
pub fn save_in_row_of_server(forms: &mut Forms, form_name: &str, guild_id: &str) {
    let row = StrMap::from([(format!("{form_name}_guild_id"), guild_id.to_string())]);
    forms.set_path_params(&row);
}

/// What the form of the page sent as `name`; empty for what it didn't send.
pub fn sent_field<'a>(request: &'a Page, name: &str) -> &'a str {
    request
        .prisme
        .checked_data()
        .and_then(|sent| sent.get(name))
        .map_or("", String::as_str)
}

/// The form `name` as it was sent, or why it is refused.
pub async fn accepted<F: RuniqueForm>(request: &Page, name: &'static str) -> Result<F, Failure> {
    match ValidationForm::try_form(request.form::<F>(name), request).await {
        Ok(form) => Ok(form.into_form()),
        Err(form) => Err(why_refused(form.forms())),
    }
}
