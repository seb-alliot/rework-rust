//! What `/admin/instances` does to a bot. The window and the button send its name.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{PATH, instances};
use administration_frame::{
    visit::Visit,
    writes::{Written, answer_of_route, done_by, drawn_again, same_in_address, texts_of},
};
use administration_servers::self_hosted;
use base_web::request::JsonBody;
use form_shared::settings_parts::field_text;
use forms_administration::BannedInstance;
use tools::{
    forms::htmx_forms::{accepted, sent_field},
    writing::translated_texts::text_with,
};

/// `POST /admin/instances/{client_id}/ban`
pub async fn ban(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let form = accepted::<BannedInstance>(&request, BannedInstance::NAME).await?;
        let mut body = texts_of(form.forms(), &["mode"]);
        let reason = field_text(form.forms(), "reason").trim();
        if !reason.is_empty() {
            body.insert("reason".to_string(), json!(reason));
        }
        let bot = same_in_address(&request, "client_id")?;
        let body = JsonBody(Value::Object(body));
        answer_of_route(self_hosted::ban(visit.engine(), visit.admin(), bot, body)).await?;
        let name = sent_field(&request, "name");
        Ok(text_with("ainst_banned", &[("name", name)]))
    }
    .await;
    drawn_again(visit, &request, PATH, written, instances).await
}

/// `POST /admin/instances/{client_id}/unban`
pub async fn unban(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let bot = same_in_address(&request, "client_id")?;
        let route = self_hosted::unban(visit.engine(), visit.admin(), bot);
        done_by(&request, route).await?;
        let name = sent_field(&request, "name");
        Ok(text_with("ainst_unbanned", &[("name", name)]))
    }
    .await;
    drawn_again(visit, &request, PATH, written, instances).await
}
