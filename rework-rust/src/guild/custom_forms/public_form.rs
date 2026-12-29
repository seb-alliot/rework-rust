//! `GET /api/public/forms/{form_id}` and `/api/public/custom-forms/{form_id}`:
//! a form as its public page shows it, to anyone who has its address.
use runique::prelude::serde_json::Value;
use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::appearance;
use base_web::{custom_domain::is_out_of_reach, response::Failure};
use entities_questionnaires::{custom_form, recruitment_form};

/// A browser asks again after half a minute, and shows what it has meanwhile.
const KEPT: [(&str, &str); 1] = [(
    "cache-control",
    "public, max-age=30, stale-while-revalidate=300",
)];

#[derive(Deserialize)]
pub struct FormInPath {
    pub(super) form_id: String,
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.public_form_not_found"))
}

/// A custom form as its public page needs it.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "custom_form::Entity")]
struct OpenForm {
    id: String,
    name: String,
    description: Option<String>,
    structure: Value,
    guild_id: String,
    theme: Option<Value>,
    custom_css: Option<String>,
    is_recruitment: bool,
    requires_discord_auth: bool,
    max_submissions_per_user: Option<i32>,
}

/// A former recruitment form: its id, name, description, structure and server.
type FormerForm = (String, String, Option<String>, Value, String);

async fn open_custom_form(db: &ADb, form_id: &str) -> Result<Option<OpenForm>, DbErr> {
    let form: Option<OpenForm> = search!(custom_form::Entity => Id eq form_id, IsActive eq true)
        .into_select()
        .into_partial_model()
        .one(db)
        .await?;
    Ok(form.filter(|form| !is_out_of_reach(&form.guild_id)))
}

/// What the page reads of a form.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownForm {
    id: String,
    name: String,
    description: Option<String>,
    structure: Value,
    guild_id: String,
    requires_discord_auth: bool,
    #[serde(flatten)]
    look: Option<Look>,
    /// Only where the address doesn't say it.
    #[serde(skip_serializing_if = "Option::is_none")]
    form_type: Option<&'static str>,
}

/// The look of a custom form.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Look {
    theme: Option<Value>,
    custom_css: Option<String>,
}

/// Its CSS was cleaned when saved, and is again before being served.
fn custom_form_shown(form: OpenForm) -> ShownForm {
    // A limit by member needs to know who answers.
    let asks_sign_in = form.is_recruitment
        || form.requires_discord_auth
        || form.max_submissions_per_user.is_some_and(|most| most != 0);
    let css = form.custom_css.map(Value::String);
    ShownForm {
        id: form.id,
        name: form.name,
        description: form.description,
        structure: form.structure,
        guild_id: form.guild_id,
        requires_discord_auth: asks_sign_in,
        look: Some(Look {
            theme: appearance::theme(form.theme.as_ref()),
            custom_css: appearance::css(css.as_ref()),
        }),
        form_type: None,
    }
}

/// `GET /api/public/forms/{form_id}`: an address doesn't say which kind of
/// form it names, so both are looked up: a former recruitment form goes before
/// a custom one.
pub async fn read_any(
    Extension(engine): Extension<AEngine>,
    Path(FormInPath { form_id }): Path<FormInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let former = search!(recruitment_form::Entity => Id eq form_id.as_str(), IsActive eq true)
        .into_select()
        .select_only()
        .columns([
            recruitment_form::Column::Id,
            recruitment_form::Column::Name,
            recruitment_form::Column::Description,
            recruitment_form::Column::Structure,
            recruitment_form::Column::GuildId,
        ])
        .into_tuple::<FormerForm>()
        .one(db);
    let (former, custom) = tokio::try_join!(former, open_custom_form(db, &form_id))?;
    let former = former.filter(|(.., guild_id)| !is_out_of_reach(guild_id));
    if let Some((id, name, description, structure, guild_id)) = former {
        let answer = ShownForm {
            id,
            name,
            description,
            structure,
            guild_id,
            // These always ask to sign in with Discord.
            requires_discord_auth: true,
            look: None,
            form_type: Some("recruitment"),
        };
        return Ok((KEPT, Json(answer)).into_response());
    }
    let form = custom.ok_or_else(not_found)?;
    let answer = ShownForm {
        form_type: Some("custom"),
        ..custom_form_shown(form)
    };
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
    Ok((KEPT, Json(custom_form_shown(form))).into_response())
}
