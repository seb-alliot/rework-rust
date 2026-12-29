//! What the page does to one form, by the rules of its route.
use runique::prelude::serde_json::{Value, json};

use base_bot::relay::Refusal;
use base_web::request::JsonBody;
use dashboard_frame::visit::member_visit::Visit;
use guild_core::access::Own;
use guild_custom_forms as custom_forms;
use tools::{
    answers::route_answers::{path_with, read_answer_or_why, read_long_answer_or_why},
    writing::translated_texts::text_with,
};

/// Changes the form `id` by `body`; a panel of the recruitment may be written again on
/// Discord meanwhile.
pub(super) async fn change(visit: &Visit, id: &str, body: Value) -> Result<Value, Refusal> {
    read_long_answer_or_why(async {
        let path = path_with("form_id", id)?;
        let member = Own(visit.member.clone());
        custom_forms::change(visit.engine(), member, path, JsonBody(body)).await
    })
    .await
}

/// Removes the form `id`, with its answers.
pub(super) async fn remove(visit: &Visit, id: &str) -> Result<Value, Refusal> {
    read_long_answer_or_why(async {
        let member = Own(visit.member.clone());
        custom_forms::remove(visit.engine(), member, path_with("form_id", id)?).await
    })
    .await
}

/// Copies the form `id` under a name of its own.
pub(super) async fn copy(visit: &Visit, id: &str) -> Result<Value, Refusal> {
    let copied: Value = read_answer_or_why(async {
        let path = path_with("form_id", id)?;
        custom_forms::read_one(visit.engine(), visit.member.clone(), path).await
    })
    .await?;
    let name = copied["form"]["name"].as_str().unwrap_or_default();
    let sent = json!({ "name": text_with("cf_copy_name", &[("name", name)]) });
    read_answer_or_why(async {
        let path = path_with("form_id", id)?;
        let member = Own(visit.member.clone());
        custom_forms::duplicate(visit.engine(), member, path, JsonBody(sent)).await
    })
    .await
}
