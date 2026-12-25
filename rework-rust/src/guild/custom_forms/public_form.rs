//! `GET /api/public/forms/{form_id}` and `/api/public/custom-forms/{form_id}`:
//! a form as its public page shows it, to anyone who has its address. Sending
//! an answer stays with the bot: it tells the staff on Discord.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::appearance;
use base::common::web::response::Failure;
use entities_questionnaires::{custom_form, recruitment_form};

/// A browser asks again after half a minute, and shows what it has meanwhile.
const KEPT: [(&str, &str); 1] = [(
    "cache-control",
    "public, max-age=30, stale-while-revalidate=300",
)];

#[derive(Deserialize)]
pub struct FormInPath {
    form_id: String,
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.public_form_not_found"))
}

async fn open_custom_form(db: &ADb, form_id: &str) -> Result<Option<custom_form::Model>, DbErr> {
    custom_form::Entity::find_by_id(form_id)
        .filter(custom_form::Column::IsActive.eq(true))
        .one(db)
        .await
}

/// What the page reads of a custom form. Its CSS was cleaned when saved, and
/// is again before being served.
fn form_as_json(form: custom_form::Model) -> Value {
    // A limit by member needs to know who answers.
    let asks_sign_in = form.is_recruitment
        || form.requires_discord_auth
        || form.max_submissions_per_user.is_some_and(|most| most != 0);
    let css = form.custom_css.map(Value::String);
    json!({
        "id": form.id,
        "name": form.name,
        "description": form.description,
        "structure": form.structure,
        "guildId": form.guild_id,
        "theme": appearance::theme(form.theme.as_ref()),
        "customCss": appearance::css(css.as_ref()),
        "requiresDiscordAuth": asks_sign_in,
    })
}

/// `GET /api/public/forms/{form_id}`: an address doesn't say which kind of
/// form it names, so the former recruitment forms are looked up first, then
/// the custom ones.
pub async fn read_any(
    Extension(engine): Extension<AEngine>,
    Path(FormInPath { form_id }): Path<FormInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let former = recruitment_form::Entity::find_by_id(form_id.as_str())
        .filter(recruitment_form::Column::IsActive.eq(true))
        .one(db)
        .await?;
    if let Some(form) = former {
        let answer = json!({
            "id": form.id,
            "name": form.name,
            "description": form.description,
            "structure": form.structure,
            "guildId": form.guild_id,
            "formType": "recruitment",
            // These always ask to sign in with Discord.
            "requiresDiscordAuth": true,
        });
        return Ok((KEPT, Json(answer)).into_response());
    }
    let Some(form) = open_custom_form(db, &form_id).await? else {
        return Err(not_found());
    };
    let mut answer = form_as_json(form);
    answer["formType"] = "custom".into();
    Ok((KEPT, Json(answer)).into_response())
}

/// `GET /api/public/custom-forms/{form_id}`.
pub async fn read_custom(
    Extension(engine): Extension<AEngine>,
    Path(FormInPath { form_id }): Path<FormInPath>,
) -> Result<Response, Failure> {
    let Some(form) = open_custom_form(&engine.db, &form_id).await? else {
        return Err(not_found());
    };
    Ok((KEPT, Json(form_as_json(form))).into_response())
}
