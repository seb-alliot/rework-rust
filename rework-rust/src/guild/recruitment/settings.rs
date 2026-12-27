//! Where the journal of the recruitment and its interviews go, and what refuses an
//! application by itself.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::auto_refusal::AutoRefusal;
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::set_if_present;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::is_truthy;
use entities_servers::guild;
use guild_core::access::Own;
use guild_recruitment_forms::{Doing, enter};

/// `{ recruitmentCategoryId, recruitmentLogChannelId, recruitmentAutoReject }`: a channel
/// left empty goes away, the automatic refusal left out stays as it is.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let sent = |name: &str| {
        let id = body.get(name).and_then(Value::as_str).map(str::trim);
        id.filter(|id| !id.is_empty()).map(str::to_string)
    };
    let category = sent("recruitmentCategoryId");
    let journal = sent("recruitmentLogChannelId");
    let refusal = body
        .get("recruitmentAutoReject")
        .filter(|sent| is_truthy(sent));
    let refusal = refusal.map(|sent| json!(AutoRefusal::read(sent)));
    let mut answer = json!({
        "ok": true,
        "recruitmentCategoryId": &category,
        "recruitmentLogChannelId": &journal,
    });
    if let Some(refusal) = &refusal {
        answer["recruitmentAutoReject"] = refusal.clone();
    }
    guild::ActiveModel {
        id: Set(member.guild_id.clone()),
        recruitment_category_id: Set(category),
        recruitment_log_channel_id: Set(journal),
        recruitment_auto_reject: set_if_present(refusal.map(Some)),
        ..Default::default()
    }
    .update(db)
    .await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(answer).into_response())
}
