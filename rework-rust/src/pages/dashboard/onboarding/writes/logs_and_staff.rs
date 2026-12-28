//! What is recorded of the messages and where the bot writes to the staff.
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::told;
use crate::presets::retentions::retention;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{communication::answers::written_by, visit::member_visit::Visit};
use forms_server_settings::{KeptLogs, ServerStaff};
use tools::forms::htmx_forms::accepted;

/// `POST …/logs`: the messages are recorded, then the channel of the logs is set.
pub async fn save_logs(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let form = accepted::<KeptLogs>(&request, KeptLogs::NAME).await?;
    guild_message_logs::check_settings(&engine.db, &visit.member).await?;
    let days = retention(form.retention()).days;
    let recorded = json!({ "enabled": true, "retentionDays": days });
    let saved = visit.send_to_bot(Method::PATCH, "/message-logs/config", &recorded);
    saved.await.map_err(told)?;
    save_settings(&visit, form.channel()).await
}

/// `POST …/staff`: the role of the staff, and the channel of its alerts.
pub async fn save_staff(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = accepted::<ServerStaff>(&request, ServerStaff::NAME).await?;
    save_settings(&visit, form.changes()).await
}

/// The channels and the roles are checked there: they must be of the server.
async fn save_settings(visit: &Visit, changes: Value) -> Result<Response, Failure> {
    let member = visit.member.clone();
    let saved = guild_settings::save_settings(visit.engine(), member, JsonBody(changes));
    written_by(saved).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
