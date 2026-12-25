//! Where the journal of the recruitment and its interviews go. Its automatic refusal is
//! kept in memory by the bot, which answers `PATCH /recruitment/config`.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::web::{request::JsonBody, response::Failure},
};
use entities_servers::guild;
use guild_core::access::Own;
use guild_recruitment_forms::{Doing, enter};

/// `{ recruitmentCategoryId, recruitmentLogChannelId }`: one left empty goes away.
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
    let answer = json!({
        "ok": true,
        "recruitmentCategoryId": &category,
        "recruitmentLogChannelId": &journal,
    });
    guild::ActiveModel {
        id: Set(member.guild_id.clone()),
        recruitment_category_id: Set(category),
        recruitment_log_channel_id: Set(journal),
        ..Default::default()
    }
    .update(db)
    .await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(answer).into_response())
}
