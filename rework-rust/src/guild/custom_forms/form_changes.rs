//! `PATCH` and `DELETE /custom-forms/{form_id}`: the settings of a form, and its removal.
//! The messages of the recruitment on Discord follow.
// Bot: customForms.ts.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};
use runique::sea_orm::TransactionTrait;

use super::{Doing, FormInPath, appearance, closure::Limits, enter, recruitment_flow, refused};
use crate::closure;
use base_database::db::now;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{date_in, is_truthy, number};
use entities_community_life::event;
use entities_questionnaires::custom_form as form;
use entities_team::staff_hierarchy as pole;
use guild_core::{access::Own, free_plan, hold_server, network::data_server_of};
use guild_recruitment_forms::{
    self as recruitment_forms,
    open_positions::{PAST_ITS_DATE, follow_candidatures, panels},
};

const HIGHEST_LIMIT: f64 = 10_000.0;

/// Counts the candidates taken since the last opening, or all of them.
const COUNT_MODES: [&str; 2] = [SINCE_OPENING, "TOTAL"];
const SINCE_OPENING: &str = "RESET";

fn wrong(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
}

/// What was sent under `key`: `None` when it doesn't change.
struct Sent<'a>(&'a Map<String, Value>);

impl Sent<'_> {
    fn text(&self, key: &str) -> Result<Option<String>, Failure> {
        let Some(sent) = self.0.get(key) else {
            return Ok(None);
        };
        let sent = sent.as_str().ok_or_else(invalid)?;
        Ok(Some(sent.to_string()))
    }

    /// A text that may be emptied.
    fn cleared_text(&self, key: &str) -> Result<Option<Option<String>>, Failure> {
        if self.0.get(key).is_some_and(Value::is_null) {
            return Ok(Some(None));
        }
        Ok(self.text(key)?.map(Some))
    }

    fn switch(&self, key: &str) -> Result<Option<bool>, Failure> {
        let sent = self.0.get(key);
        sent.map(|sent| sent.as_bool().ok_or_else(invalid))
            .transpose()
    }

    /// Nothing, or 0, is no limit.
    fn limit(&self, key: &str) -> Result<Option<Option<i32>>, Failure> {
        let Some(sent) = self.0.get(key) else {
            return Ok(None);
        };
        if sent.is_null() || sent == "" || sent.as_f64() == Some(0.0) {
            return Ok(Some(None));
        }
        let most = number(Some(sent))
            .filter(|most| most.fract() == 0.0 && (1.0..=HIGHEST_LIMIT).contains(most))
            .ok_or_else(|| wrong("api.custom_form_limit_invalid"))?;
        Ok(Some(Some(most as i32)))
    }

    fn closing_date(&self) -> Result<Option<Option<NaiveDateTime>>, Failure> {
        let at = match self.0.get("closesAt") {
            None => return Ok(None),
            Some(Value::Null) => return Ok(Some(None)),
            Some(Value::String(at)) if at.is_empty() => return Ok(Some(None)),
            Some(at) => at.as_str().and_then(date_in),
        };
        let at = at.ok_or_else(|| wrong("api.custom_form_date_invalid"))?;
        if at <= now() {
            return Err(wrong("api.custom_form_date_past"));
        }
        Ok(Some(Some(at)))
    }

    fn count_mode(&self) -> Result<Option<String>, Failure> {
        let Some(sent) = self.0.get("acceptedCapMode") else {
            return Ok(None);
        };
        let mode = sent.as_str().filter(|mode| COUNT_MODES.contains(mode));
        let mode = mode.ok_or_else(|| wrong("api.custom_form_count_mode_unknown"))?;
        Ok(Some(mode.to_string()))
    }
}

fn invalid() -> Failure {
    wrong("api.custom_form_invalid")
}

/// `value` when it was sent, else what the row holds.
fn changed<T: Into<runique::sea_orm::Value>>(value: Option<T>) -> runique::sea_orm::ActiveValue<T> {
    value.map_or(NotSet, Set)
}

/// `PATCH /custom-forms/{form_id}`: only what was sent changes.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(FormInPath { form_id }): Path<FormInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Writing).await?;
    let sent = Sent(body.as_object().ok_or_else(invalid)?);
    let pole_id = sent.cleared_text("hierarchyId")?;
    if let Some(Some(pole_id)) = &pole_id {
        let staff_data_id = data_server_of(db, &member.guild_id, pole::Entity).await;
        let of_server = search!(pole::Entity =>
            Id eq pole_id.as_str(), GuildId eq staff_data_id);
        if of_server.count(db).await? == 0 {
            return Err(wrong("api.custom_form_pole_not_found"));
        }
    }
    let most_answers = sent.limit("maxSubmissions")?;
    let mut closes_at = sent.closing_date()?;
    let count_mode = sent.count_mode()?;
    let is_recruitment = sent.switch("isRecruitment")?;
    let mut is_active = sent.switch("isActive")?;
    let structure = sent.0.get("structure").filter(|sent| is_truthy(sent));
    let flow = sent.0.get("recruitmentFlow");
    let mut changes = form::ActiveModel {
        name: changed(sent.text("name")?),
        description: changed(sent.cleared_text("description")?),
        structure: changed(structure.cloned()),
        is_recruitment: changed(is_recruitment),
        requires_discord_auth: changed(sent.switch("requiresDiscordAuth")?),
        max_submissions_per_user: changed(sent.limit("maxSubmissionsPerUser")?),
        max_submissions: changed(most_answers),
        max_pending_candidatures: changed(sent.limit("maxPendingCandidatures")?),
        max_accepted_candidatures: changed(sent.limit("maxAcceptedCandidatures")?),
        accepted_cap_mode: changed(count_mode.clone()),
        // Served on a public page: cleaned before it is kept.
        theme: changed(
            sent.0
                .get("theme")
                .map(|sent| appearance::theme(Some(sent))),
        ),
        custom_css: changed(
            sent.0
                .get("customCss")
                .map(|sent| appearance::css(Some(sent))),
        ),
        hierarchy_id: changed(pole_id),
        recruitment_flow: changed(flow.map(recruitment_flow::read)),
        ..Default::default()
    };

    let on_free_plan =
        is_recruitment == Some(true) && free_plan::is_on(db, &member.guild_id).await?;
    let transaction = db.begin().await?;
    if on_free_plan {
        // Two forms turned into recruitment at once could pass the limit of the plan.
        hold_server(&transaction, &data_id).await?;
    }
    let current = search!(form::Entity => Id eq form_id.as_str(), GuildId eq data_id.as_str())
        .into_select()
        .lock_exclusive()
        .one(&transaction)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.custom_form_not_found"))?;
    if is_recruitment == Some(true) && !current.is_recruitment {
        let most = recruitment_forms::MOST_ON_FREE_PLAN;
        if on_free_plan && recruitment_forms::how_many(&transaction, &data_id).await? >= most {
            let limit = (recruitment_forms::NAMED_ON_FREE_PLAN, most);
            return Err(free_plan::over_limit(db, &member.guild_id, limit).await);
        }
        // Its switch is hidden from then on: a form closed meanwhile would stay so.
        is_active = is_active.or(Some(true));
    }
    // Opening or closing by hand takes over from what closed it by itself.
    let is_switched = is_active.is_some_and(|is_active| is_active != current.is_active);
    if is_switched {
        changes.auto_closed_reason = Set(None);
    }
    if is_switched && is_active == Some(true) {
        let mut limits = Limits {
            closes_at: closes_at.unwrap_or(current.closes_at),
            most: most_answers.unwrap_or(current.max_submissions),
        };
        let answers = limits.answers(&transaction, &current.id).await?;
        if limits.reached(answers) == Some(PAST_ITS_DATE) {
            // Left there, it would close the form again a minute later.
            closes_at = Some(None);
            limits.closes_at = None;
        }
        if limits.reached(answers).is_some() {
            return Err(wrong("api.custom_form_full"));
        }
        let mode = count_mode.as_deref().unwrap_or(&current.accepted_cap_mode);
        if mode == SINCE_OPENING {
            changes.accepted_count = Set(0);
        }
    }
    changes.id = Set(current.id);
    changes.is_active = changed(is_active);
    changes.closes_at = changed(closes_at);
    changes.updated_at = Set(now());
    changes.update(&transaction).await?;
    transaction.commit().await?;

    closure::follow(db, &form_id).await;
    if !is_switched {
        // Opened by hand, it would close again at once.
        follow_candidatures(db, &form_id).await;
    }
    panels::refresh(db, &form_id).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `DELETE /custom-forms/{form_id}`: the events it registered for stay, without a form.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(FormInPath { form_id }): Path<FormInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Removing).await?;
    let transaction = db.begin().await?;
    let detached = event::ActiveModel {
        form_id: Set(None),
        updated_at: Set(now()),
        ..Default::default()
    };
    event::Entity::update_many()
        .set(detached)
        .filter(event::Column::FormId.eq(form_id.as_str()))
        .filter(event::Column::GuildId.eq(data_id.as_str()))
        .exec(&transaction)
        .await?;
    form::Entity::delete_many()
        .filter(form::Column::Id.eq(form_id.as_str()))
        .filter(form::Column::GuildId.eq(data_id.as_str()))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    panels::refresh(db, &form_id).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
