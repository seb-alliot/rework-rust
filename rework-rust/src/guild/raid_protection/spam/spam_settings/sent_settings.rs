//! `PATCH /raid-protection/spam`: the settings as the API sends them, before `change`.
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
};

use super::{answers::settings_as_json, change, check_write};
use crate::answer_of;
use base_web::{request::JsonBody, response::Failure};
use guild_core::access::Own;

const CHANGEABLE: [&str; 22] = [
    "enabled",
    "shadowMode",
    "logThreshold",
    "deleteThreshold",
    "timeoutThreshold",
    "banThreshold",
    "timeoutMinutes",
    "alertChannelId",
    "publicMessageEnabled",
    "publicMessage",
    "bypassRoleIds",
    "bypassChannelIds",
    "typingSignalEnabled",
    "pasteSignalEnabled",
    "crossChannelEnabled",
    "duplicateEnabled",
    "cadenceEnabled",
    "contentEnabled",
    "trustEnabled",
    "windowSeconds",
    "crossChannelThreshold",
    "duplicateSimilarity",
];
/// Discord silences for twenty-eight days at the most.
const LONGEST_TIMEOUT_MINUTES: i64 = 28 * 24 * 60;

pub async fn configure(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    check_write(&engine.db, &member).await?;
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, &t(why));
    let Value::Object(mut sent) = sent else {
        return Err(refused("api.body_missing"));
    };
    sent.retain(|name, _| CHANGEABLE.contains(&name.as_str()));
    if let Some(minutes) = sent.get("timeoutMinutes") {
        let is_possible = |minutes: i64| (1..=LONGEST_TIMEOUT_MINUTES).contains(&minutes);
        if !minutes.as_i64().is_some_and(is_possible) {
            return Err(refused("api.spam_timeout_out_of_range"));
        }
    }
    let saved = change(&engine, &member, sent).await?;
    Ok(answer_of("config", settings_as_json(&saved)))
}
