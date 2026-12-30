//! What is changed of the automatic answers: `POST /triggers`, `PATCH` and `DELETE` at
//! `/triggers/{trigger_id}`. The bot, which keeps them in memory, is told each time.
use runique::sea_orm::ActiveValue::{self, Unchanged};
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::tf,
};

use super::{answering::rules, auto_responses::answer_as_json, enter, refused};
use base_bot::told::after_write::{AUTO_RESPONSES, tell_bot};
use base_database::db::{set_if_present, set_if_sent};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::strings_in,
    patterns::{is_readable, is_unsafe, refers_back},
    sent_values::{is_truthy, length},
};
use entities_automations::auto_response::{ActiveModel, Entity, Model};
use guild_core::{
    access::{Doing, InGuild, Own},
    role_grants::check_may_give,
};

/// How the trigger is compared to a message: as a regular expression.
pub(crate) const PATTERN: &str = "REGEX";
/// The pattern is tried on every message.
pub(crate) const LONGEST_PATTERN: usize = 200;

#[derive(Deserialize)]
pub struct TriggerInPath {
    trigger_id: String,
}

/// `POST /triggers`.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let entered = enter(db, &member, Doing::Writing).await?;
    if !is_truthy(&body["trigger"]) {
        return Err(bad_request("api.trigger_needed"));
    }
    let mut answer = changes_in(&body)?;
    check(&answer, None)?;
    check_role(&member, &answer).await?;

    answer.guild_id = Set(entered.data_id);
    let answer = answer.insert(db).await?;
    tell(&engine, &member, &answer.guild_id).await;
    Ok(shown(&answer))
}

/// `PATCH /triggers/{trigger_id}`: what is sent, the rest staying as it is.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TriggerInPath { trigger_id }): Path<TriggerInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let entered = enter(db, &member, Doing::Writing).await?;
    if !is_truthy(&body) {
        return Err(bad_request("api.body_missing"));
    }
    let saved = search!(Entity => Id eq trigger_id, GuildId eq entered.data_id)
        .first(db)
        .await?
        .ok_or_else(not_found)?;
    let mut changes = changes_in(&body)?;
    check(&changes, Some(&saved))?;
    check_role(&member, &changes).await?;

    let answer = if changes.is_changed() {
        changes.id = Unchanged(saved.id);
        changes.update(db).await?
    } else {
        saved
    };
    tell(&engine, &member, &answer.guild_id).await;
    Ok(shown(&answer))
}

/// `DELETE /triggers/{trigger_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TriggerInPath { trigger_id }): Path<TriggerInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let entered = enter(db, &member, Doing::Removing).await?;
    let saved = search!(Entity => Id eq trigger_id, GuildId eq entered.data_id)
        .first(db)
        .await?
        .ok_or_else(not_found)?;
    let data_id = saved.guild_id.clone();
    saved.delete(db).await?;
    tell(&engine, &member, &data_id).await;
    Ok(Json(json!({ "success": true })).into_response())
}

fn shown(answer: &Model) -> Response {
    Json(json!({ "autoResponse": answer_as_json(answer) })).into_response()
}

/// `data_id` keeps the answers: the main server, in a network.
async fn tell(engine: &AEngine, member: &InGuild, data_id: &str) {
    rules::forget(engine, data_id).await;
    forget_server_at_once(engine, &member.guild_id).await;
    tell_bot(&member.guild_id, AUTO_RESPONSES);
}

/// The fields `sent`; an empty choice leaves the usual one.
fn changes_in(sent: &Value) -> Result<ActiveModel, Failure> {
    let written = |name: &str| set_if_sent(sent, name, text);
    let chosen = |name: &str| -> Result<ActiveValue<String>, Failure> {
        let choice = sent.get(name).map(text).transpose()?.flatten();
        Ok(set_if_present(choice))
    };
    let is_on = |name: &str| match sent.get(name) {
        None | Some(Value::Null) => Ok(NotSet),
        Some(Value::Bool(is_on)) => Ok(Set(*is_on)),
        Some(_) => Err(bad_request("api.payload_invalid")),
    };
    let several = |name: &str| match sent.get(name) {
        None | Some(Value::Null) => Ok(NotSet),
        Some(list @ Value::Array(all)) => {
            let texts: Vec<String> = strings_in(list).map(str::to_string).collect();
            if texts.len() < all.len() {
                return Err(bad_request("api.payload_invalid"));
            }
            Ok(Set(Some(texts)))
        }
        Some(_) => Err(bad_request("api.payload_invalid")),
    };
    let trigger = match sent.get("trigger") {
        None => NotSet,
        Some(trigger) => Set(text(trigger)?.ok_or_else(|| bad_request("api.trigger_needed"))?),
    };
    Ok(ActiveModel {
        trigger,
        response: written("response")?,
        match_type: chosen("matchType")?,
        enabled: is_on("enabled")?,
        role_id_to_add: written("roleIdToAdd")?,
        role_id_to_remove: written("roleIdToRemove")?,
        delete_trigger: is_on("deleteTrigger")?,
        close_ticket: is_on("closeTicket")?,
        reject_form: is_on("rejectForm")?,
        allowed_role_ids: several("allowedRoleIds")?,
        banned_role_ids: several("bannedRoleIds")?,
        allowed_channel_ids: several("allowedChannelIds")?,
        banned_channel_ids: several("bannedChannelIds")?,
        trigger_type: chosen("triggerType")?,
        form_id: written("formId")?,
        form_question_label: written("formQuestionLabel")?,
        ticket_type_id: written("ticketTypeId")?,
        ticket_question_label: written("ticketQuestionLabel")?,
        reactions: several("reactions")?,
        actions: set_if_present(
            sent.get("actions")
                .map(|actions| Some(actions.clone()).filter(|actions| !actions.is_null())),
        ),
        response_destination: chosen("responseDestination")?,
        response_channel_id: written("responseChannelId")?,
        relay_to_staff_server: is_on("relayToStaffServer")?,
        ..<ActiveModel as Default>::default()
    })
}

/// `None` for an empty one, which the bot reads as nothing.
fn text(sent: &Value) -> Result<Option<String>, Failure> {
    match sent {
        Value::Null => Ok(None),
        Value::String(text) => Ok(Some(text.clone()).filter(|text| !text.is_empty())),
        _ => Err(bad_request("api.payload_invalid")),
    }
}

/// What the answer will hold: what is sent, or what is saved.
fn kept<'a, T: Into<runique::sea_orm::Value>>(
    sent: &'a ActiveValue<T>,
    saved: Option<&'a T>,
) -> Option<&'a T> {
    match sent {
        Set(sent) | Unchanged(sent) => Some(sent),
        NotSet => saved,
    }
}

/// Refuses an answer that does nothing, and a pattern that would hold the bot.
fn check(sent: &ActiveModel, saved: Option<&Model>) -> Result<(), Failure> {
    let match_type = kept(&sent.match_type, saved.map(|saved| &saved.match_type));
    let is_sent = sent.trigger.is_set() || sent.match_type.is_set();
    if is_sent
        && match_type.is_some_and(|kind| kind == PATTERN)
        && let Some(pattern) = kept(&sent.trigger, saved.map(|saved| &saved.trigger))
    {
        check_pattern(pattern)?;
    }

    let has_text = |sent, saved| kept(sent, saved).is_some_and(Option::is_some);
    let is_on = |sent, saved| kept(sent, saved).is_some_and(|is_on: &bool| *is_on);
    let reactions = kept(&sent.reactions, saved.map(|saved| &saved.reactions));
    let actions = kept(&sent.actions, saved.map(|saved| &saved.actions));
    let does_something = has_text(&sent.response, saved.map(|saved| &saved.response))
        || has_text(
            &sent.role_id_to_add,
            saved.map(|saved| &saved.role_id_to_add),
        )
        || has_text(
            &sent.role_id_to_remove,
            saved.map(|saved| &saved.role_id_to_remove),
        )
        || is_on(
            &sent.delete_trigger,
            saved.map(|saved| &saved.delete_trigger),
        )
        || is_on(&sent.close_ticket, saved.map(|saved| &saved.close_ticket))
        || is_on(&sent.reject_form, saved.map(|saved| &saved.reject_form))
        || reactions
            .and_then(Option::as_ref)
            .is_some_and(|reactions| !reactions.is_empty())
        || actions.and_then(Option::as_ref).is_some_and(is_truthy);
    if does_something {
        Ok(())
    } else {
        Err(bad_request("api.trigger_without_action"))
    }
}

fn check_pattern(pattern: &str) -> Result<(), Failure> {
    if length(pattern) > LONGEST_PATTERN {
        let why = tf("api.trigger_pattern_too_long", &[LONGEST_PATTERN]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    if refers_back(pattern) {
        return Err(bad_request("api.trigger_pattern_refers_back"));
    }
    if is_unsafe(pattern) {
        return Err(bad_request("api.trigger_pattern_too_costly"));
    }
    if !is_readable(pattern) {
        return Err(bad_request("api.tag_rule_regex_invalid"));
    }
    Ok(())
}

/// The bot gives the role for the member: they must be able to give it themselves.
async fn check_role(member: &InGuild, sent: &ActiveModel) -> Result<(), Failure> {
    match kept(&sent.role_id_to_add, None) {
        Some(Some(role_id)) => check_may_give(member, &[role_id]).await,
        _ => Ok(()),
    }
}

fn bad_request(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
}

fn not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.trigger_not_found")
}
