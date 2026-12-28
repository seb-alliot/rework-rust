//! What becomes of the draft: tried out, sent, or kept as a template.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::shown_again;
use crate::broadcast::{PATH, draft_answer::DraftAnswer};
use administration_communication::broadcast as rules;
use administration_frame::{
    visit::Visit,
    writes::{Written, answer_of_route},
};
use base_web::request::JsonBody;
use dashboard_frame::economy::page_writes::sent_form_values;
use forms_administration::Announcement;
use tools::{forms::htmx_forms::refused, writing::translated_texts::text};

/// `POST /admin/broadcast/simulate`: nothing goes out.
pub async fn simulate(visit: Visit, request: Page) -> Response {
    hand_over(visit, request, true).await
}

/// `POST /admin/broadcast/send`: at once, or at its date.
pub async fn send(visit: Visit, request: Page) -> Response {
    hand_over(visit, request, false).await
}

async fn hand_over(visit: Visit, request: Page, is_dry: bool) -> Response {
    let answer = async {
        let sent = sent_form_values::<Announcement>(&request).await?;
        let mut body = announcement_in(sent);
        body["dryRun"] = json!(is_dry);
        if is_dry {
            body["scheduledAt"] = Value::Null;
        }
        let path = "/api/admin/broadcast";
        visit.send_to_bot(Method::POST, path, &body).await
    }
    .await;
    match answer {
        Ok(answer) => DraftAnswer::read(answer).shown(request),
        Err(failure) => refused(&request, failure, PATH).await,
    }
}

/// What the bot and our route read: a poll or a request for feedback only when its box
/// is on, and a date only when it is wanted.
fn announcement_in(mut sent: Value) -> Value {
    let [poll, feedback, later] =
        ["poll", "feedback", "later"].map(|name| sent[name] == json!(true));
    let wanted = [
        ("pollOptions", poll),
        ("feedbackLabel", feedback),
        ("pollClosesAt", poll || feedback),
        ("scheduledAt", later),
    ];
    if let Value::Object(fields) = &mut sent {
        for (name, is_wanted) in wanted {
            if !is_wanted {
                fields.remove(name);
            }
        }
        for box_name in ["poll", "feedback", "later"] {
            fields.remove(box_name);
        }
    }
    sent
}

/// `POST /admin/broadcast/templates/save`: the draft, under a `name`.
pub async fn save_template(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let sent = sent_form_values::<Announcement>(&request).await?;
        let body = JsonBody(announcement_in(sent));
        let route = rules::templates::add(visit.engine(), visit.admin(), body);
        answer_of_route(route).await?;
        Ok(text("cns_bc_template_saved"))
    }
    .await;
    shown_again(visit, &request, written).await
}
