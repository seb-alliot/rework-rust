//! `POST /api/public/custom-forms/{form_id}/submit` and `/api/public/forms/{form_id}/submit`:
//! an answer to a form, from its public page. What it sets off on Discord follows, without
//! making the visitor wait.
// Bot: publicForms.ts; customFormService.ts, `submitCustomForm`.
mod afterwards;

use std::sync::{Arc, LazyLock};

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::TransactionTrait,
};
use sea_query::{Expr, ExprTrait};

use super::{
    closure::{self, Limits},
    public_form::FormInPath,
};
use afterwards::Answered;
use base_auth::{session::Session, signed_in::SignedIn};
use base_database::db::{now, short_id};
use base_discord::server_content::server::User;
use base_web::{
    custom_domain::is_out_of_reach,
    limits::rate_limiter,
    request::{JsonBody, VisitorIp},
    response::Failure,
};
use base_writing::sent_values::text;
use entities_questionnaires::{
    custom_form as form,
    custom_form_submission::{self as answer, ActiveModel, Model},
    recruitment_candidature::{self as candidature, CandidatureStatus},
    recruitment_form as former,
};
use guild_core::{language::spoken_on, public_page::admit};

/// Five answers in a minute, whatever the form.
static SENT: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(5, 60));

/// The member signed in, when there is one.
type Visitor = Option<Arc<Session>>;

fn visitor_of(member: Result<SignedIn, Response>) -> Visitor {
    member.ok().map(|SignedIn(session)| session)
}

fn created(id: &str) -> Response {
    let answer = json!({ "ok": true, "id": id });
    (StatusCode::CREATED, Json(answer)).into_response()
}

/// `POST /api/public/custom-forms/{form_id}/submit`
pub async fn send_custom(
    Extension(engine): Extension<AEngine>,
    Path(FormInPath { form_id }): Path<FormInPath>,
    ip: VisitorIp,
    member: Result<SignedIn, Response>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let id = take_custom(&engine, &form_id, &ip, visitor_of(member), &body).await?;
    Ok(created(&id))
}

/// `POST /api/public/forms/{form_id}/submit`
pub async fn send_former(
    Extension(engine): Extension<AEngine>,
    Path(FormInPath { form_id }): Path<FormInPath>,
    ip: VisitorIp,
    member: Result<SignedIn, Response>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let id = take_former(&engine, &form_id, &ip, visitor_of(member), &body).await?;
    Ok(created(&id))
}

fn sign_in() -> Failure {
    Failure::because(StatusCode::UNAUTHORIZED, "api.form_sign_in")
}

fn not_found() -> Failure {
    Failure::unknown("api.public_form_not_found")
}

/// What was answered, by question.
fn answers_in(body: &Value) -> Result<&Value, Failure> {
    let answers = body.get("data");
    answers
        .filter(|answers| answers.is_object() || answers.is_array())
        .ok_or_else(|| Failure::wrong("api.form_answers_missing"))
}

/// A text of the body, unless it is empty.
fn said(body: &Value, key: &str) -> Option<String> {
    let said = text(body.get(key));
    (!said.is_empty()).then(|| said.to_string())
}

/// Keeps what a visitor answered to a custom form; gives the identifier of the answer.
pub async fn take_custom(
    engine: &AEngine,
    form_id: &str,
    ip: &VisitorIp,
    visitor: Visitor,
    body: &Value,
) -> Result<String, Failure> {
    admit(&SENT, ip, "api.too_many_requests_minute")?;
    let db = &engine.db;
    let form = search!(form::Entity => Id eq form_id, IsActive eq true)
        .first(db)
        .await?
        .filter(|form| !is_out_of_reach(&form.guild_id))
        .ok_or_else(not_found)?;
    let most_by_member = form.max_submissions_per_user.filter(|most| *most != 0);
    let asks_sign_in =
        form.is_recruitment || form.requires_discord_auth || most_by_member.is_some();
    if asks_sign_in && visitor.is_none() {
        return Err(sign_in());
    }
    let answers = answers_in(body)?;
    let name = visitor.as_ref().map(|member| member.username.clone());
    let name = name.filter(|name| !name.is_empty());
    // Without signing in, who answers is only what they say.
    let user_id = match &visitor {
        Some(member) => member.user_id.clone(),
        None => said(body, "discordId").unwrap_or_default(),
    };
    let new = ActiveModel {
        form_id: Set(form.id.clone()),
        guild_id: Set(form.guild_id.clone()),
        user_id: Set(Some(user_id)),
        username: Set(name.or_else(|| said(body, "username"))),
        user_tag: Set(said(body, "userTag")),
        data: Set(answers.clone()),
        ..Default::default()
    };
    let saved = save(engine, &form, most_by_member, new).await?;
    let id = saved.id.clone();
    let answered = Answered {
        engine: engine.clone(),
        is_signed_in: visitor.is_some(),
        form,
        saved,
    };
    tokio::spawn(answered.follow());
    Ok(id)
}

/// Keeps what a member answered over Discord, which says who they are. The refusals are
/// theirs to read.
pub async fn take_on_discord(
    engine: &AEngine,
    form: form::Model,
    member: &User,
    answers: Value,
) -> Result<(), Failure> {
    let most_by_member = form.max_submissions_per_user.filter(|most| *most != 0);
    let new = ActiveModel {
        form_id: Set(form.id.clone()),
        guild_id: Set(form.guild_id.clone()),
        user_id: Set(Some(member.id.clone())),
        username: Set(Some(member.username.clone())),
        user_tag: Set(Some(member.tag())),
        data: Set(answers),
        ..Default::default()
    };
    let saved = save(engine, &form, most_by_member, new).await?;
    let answered = Answered {
        engine: engine.clone(),
        is_signed_in: true,
        form,
        saved,
    };
    tokio::spawn(answered.follow());
    Ok(())
}

/// Counts and writes while the form is held: two answers at once don't pass its limits.
async fn save(
    engine: &AEngine,
    form: &form::Model,
    most_by_member: Option<i32>,
    new: ActiveModel,
) -> Result<Model, Failure> {
    let db = &engine.db;
    let transaction = db.begin().await?;
    let is_counted = form.max_submissions.is_some() || form.max_submissions_per_user.is_some();
    if is_counted {
        form::Entity::find_by_id(form.id.as_str())
            .select_only()
            .column(form::Column::Id)
            .lock_exclusive()
            .into_tuple::<String>()
            .one(&transaction)
            .await?;
    }
    let limits = Limits::of(form);
    let answers = limits.answers(&transaction, &form.id).await?;
    if let Some(reached) = limits.reached(answers) {
        let why = closure::said(reached, &spoken_on(db, &form.guild_id).await);
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    if let Some(most) = most_by_member {
        let user_id = new.user_id.clone().take().flatten().unwrap_or_default();
        let theirs = search!(answer::Entity => FormId eq form.id.as_str(), UserId eq user_id)
            .into_select()
            .count(&transaction)
            .await?;
        if theirs >= u64::try_from(most).unwrap_or(0) {
            let lang = spoken_on(db, &form.guild_id).await;
            let why = lang.get("bot.y2_cf_limit");
            let why = why.replace("{count}", &theirs.to_string());
            return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
        }
    }
    let saved = new.insert(&transaction).await?;
    transaction.commit().await?;
    Ok(saved)
}

/// Keeps what a member answered to a former recruitment form, which always asks to sign
/// in; gives the identifier of their application.
pub async fn take_former(
    engine: &AEngine,
    form_id: &str,
    ip: &VisitorIp,
    visitor: Visitor,
    body: &Value,
) -> Result<String, Failure> {
    admit(&SENT, ip, "api.too_many_requests_minute")?;
    let db = &engine.db;
    let form = search!(former::Entity => Id eq form_id, IsActive eq true)
        .first(db)
        .await?
        .filter(|form| !is_out_of_reach(&form.guild_id))
        .ok_or_else(not_found)?;
    let member = visitor.ok_or_else(sign_in)?;
    let answers = answers_in(body)?;
    let name = Some(member.username.clone()).filter(|name| !name.is_empty());
    let transaction = db.begin().await?;
    let new = candidature::ActiveModel {
        id: Set(short_id()),
        guild_id: Set(form.guild_id.clone()),
        form_id: Set(Some(form.id.clone())),
        discord_id: Set(Some(member.user_id.clone())),
        email: Set(said(body, "email")),
        username: Set(name.or_else(|| said(body, "username"))),
        data: Set(answers.clone()),
        status: Set(CandidatureStatus::Pending),
        ..Default::default()
    };
    let saved = new.insert(&transaction).await?;
    let count = former::Column::SubmissionsCount;
    former::Entity::update_many()
        .col_expr(count, Expr::col(count).add(1))
        .col_expr(former::Column::UpdatedAt, Expr::value(now()))
        .filter(former::Column::Id.eq(form.id.as_str()))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    let id = saved.id.clone();
    tokio::spawn(afterwards::follow_former(engine.clone(), form.name, saved));
    Ok(id)
}
