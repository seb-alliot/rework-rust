//! What the pages of this section send: their forms go to the routes that hold the
//! rights, the limits and the refusals, or to the bot for what only it does.
use chrono::{NaiveDateTime, TimeDelta, TimeZone};
use chrono_tz::Tz;
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use crate::dashboard::shared::{
    answers::{refusal_texts, route_answers::read_long_answer_or_say},
    forms::htmx_forms::{
        is_from_htmx, refused, saying_also_for_information, saying_also_partly, telling_in_page,
        why_refused, with_failure_message,
    },
    page::{member_visit::Visit, opened_page::OpenedPage},
    writing::translated_texts::text,
};
use base::{bot::relay::Refusal, common::web::response::Failure};
use form_shared::page_form::PageForm;

/// What `request` sent with the form `F`, as the route of its change reads it.
pub async fn sent_form_values<F: PageForm>(request: &Page) -> Result<Value, Failure> {
    let form = request.form::<F>(F::NAME);
    let form = match ValidationForm::try_form(form, request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Err(why_refused(form.forms())),
    };
    let sent = request.prisme.checked_data().cloned().unwrap_or_default();
    Ok(Value::Object(form.body(&sent)))
}

/// What `route`, the call of one of our routes, answers to a change.
pub async fn answer_of_write(
    route: impl Future<Output = impl IntoResponse>,
) -> Result<Value, Failure> {
    let answer = read_long_answer_or_say::<Value>(route).await;
    answer.map_err(|why| Failure::refused(StatusCode::BAD_REQUEST, &why))
}

/// The same for what the bot does, at `path` of the server's API.
pub async fn ask_bot_to_change(
    visit: &Visit,
    method: Method,
    path: &str,
    body: &Value,
) -> Result<Value, Failure> {
    let answer = visit.send_to_bot(method, path, body).await;
    answer.map_err(refused_by)
}

fn refused_by(refusal: Refusal) -> Failure {
    Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal))
}

/// What a change says once it is made: over the page and, for some, on it, where the
/// Svelte dashboard has an `InlineFeedback`.
#[derive(Default)]
pub struct Said {
    /// Three at most, empty when nothing is said over the page.
    notices: Vec<String>,
    on_page: String,
    also: Option<Also>,
}

/// A second notification.
enum Also {
    ForInformation(String),
    /// What didn't go through.
    Partly(String),
}

impl Said {
    /// `name`: that of a text.
    pub fn of(name: &str) -> Self {
        Self {
            notices: vec![text(name)],
            ..Self::default()
        }
    }

    /// Several changes made at once say each their own.
    pub fn all(names: &[&str]) -> Self {
        Self {
            notices: names.iter().map(|name| text(name)).collect(),
            ..Self::default()
        }
    }

    /// What is said over the page opened again.
    pub fn in_short(&self) -> String {
        self.notices.join(" · ")
    }

    pub fn on_page(mut self, name: &str) -> Self {
        self.on_page = text(name);
        self
    }

    /// The same, already written.
    pub fn written_on_page(mut self, words: String) -> Self {
        self.on_page = words;
        self
    }

    pub fn and_for_information(mut self, words: String) -> Self {
        self.also = Some(Also::ForInformation(words));
        self
    }

    pub fn but(mut self, words: String) -> Self {
        self.also = Some(Also::Partly(words));
        self
    }

    /// `part`, which says it.
    pub fn over(self, part: Response) -> Response {
        let part = telling_in_page(part, &self.on_page, &self.notices);
        match self.also {
            Some(Also::ForInformation(words)) => saying_also_for_information(part, &words),
            Some(Also::Partly(words)) => saying_also_partly(part, &words),
            None => part,
        }
    }
}

/// The answer to a change that was refused, or sent without htmx: the page stays as
/// it is, or is opened again. `None` when its part is still to draw.
pub async fn answer_at_once(
    request: &Page,
    opened: &OpenedPage,
    failure: Option<Failure>,
    said: &str,
) -> Option<Response> {
    if let Some(failure) = failure {
        return Some(refused(request, failure, &opened.address()).await);
    }
    if !is_from_htmx(&request.headers) {
        return Some(opened.again(request, said).await);
    }
    None
}

/// `part`, which says `said` when there is something to say.
pub fn saying_if_any(part: Response, said: &str) -> Response {
    if said.is_empty() {
        part
    } else {
        with_failure_message(part, said)
    }
}

/// The instant of `written`, as the clocks of the server say it. An hour they skip
/// goes to the next one.
pub fn instant_in(zone: &Tz, written: NaiveDateTime) -> Option<DateTime<Utc>> {
    let instant = |written: NaiveDateTime| zone.from_local_datetime(&written).earliest();
    let instant = instant(written).or_else(|| instant(written + TimeDelta::hours(1)))?;
    Some(instant.with_timezone(&Utc))
}
