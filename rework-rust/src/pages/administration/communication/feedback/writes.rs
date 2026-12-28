//! What `/admin/feedback` changes. The bot tells the authors.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{PATH, STATUSES, feedback};
use administration_frame::{
    visit::Visit,
    writes::{Written, drawn_again, part_of_address},
};
use dashboard_frame::economy::page_writes::sent_form_values;
use form_shared::settings_parts::field_text;
use forms_administration::{FeedbackReply, FeedbackStatus, FeedbackStatuses};
use tools::{
    forms::htmx_forms::accepted,
    writing::translated_texts::{text, text_with},
};

/// `POST /admin/feedback/{feedback_id}/reply`
pub async fn reply(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let form = accepted::<FeedbackReply>(&request, FeedbackReply::NAME).await?;
        let body = json!({ "content": field_text(form.forms(), "content") });
        let report = part_of_address(&request, "feedback_id");
        let path = format!("/api/feedback/{report}/messages");
        visit.send_to_bot(Method::POST, &path, &body).await?;
        Ok(text("toast_reply_sent"))
    }
    .await;
    shown_again(visit, &request, written).await
}

/// `POST /admin/feedback/{feedback_id}/status`: what is typed goes along with it.
pub async fn set_status(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let sent = sent_form_values::<FeedbackStatus>(&request).await?;
        let status = sent["status"].as_str().unwrap_or_default();
        let mut body = json!({ "status": status });
        let message = sent["content"].as_str().unwrap_or_default();
        if !message.is_empty() {
            body["message"] = json!(message);
        }
        let report = part_of_address(&request, "feedback_id");
        let path = format!("/api/admin/feedback/{report}/status");
        visit.send_to_bot(Method::POST, &path, &body).await?;
        let known = STATUSES.into_iter().find(|(value, ..)| *value == status);
        let label = known.map_or_else(|| status.to_string(), |(_, name, _)| text(name));
        Ok(text_with("toast_status_changed", &[("label", &label)]))
    }
    .await;
    shown_again(visit, &request, written).await
}

/// `POST /admin/feedback/statuses`: the reports picked, given the same status.
pub async fn set_statuses(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let body = sent_form_values::<FeedbackStatuses>(&request).await?;
        let path = "/api/admin/feedback/bulk-status";
        let answer = visit.send_to_bot(Method::POST, path, &body).await?;
        let count = answer["updated"].as_i64().unwrap_or_default().to_string();
        Ok(text_with("admin_feedback_bulk_done", &[("count", &count)]))
    }
    .await;
    shown_again(visit, &request, written).await
}

async fn shown_again(visit: Visit, request: &Page, written: Written) -> Response {
    let draw = |visit: Visit| feedback(visit.asked(), visit);
    drawn_again(visit, request, PATH, written, draw).await
}
