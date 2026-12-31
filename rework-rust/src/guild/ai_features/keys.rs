//! `/ai/keys`: the keys of AI of a server. Outside Anthropic, whose model Kotbo picks, the
//! server chooses the one of each key.
use runique::{
    aliases::ADb,
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    sea_orm::{ActiveValue::Unchanged, TransactionTrait},
};

use super::{
    answer, choices, enter, note,
    providers::{self, ANTHROPIC, PROVIDERS, Unread},
};
use crate::formulaires::{KeyLimits, KeyModel, NewKey};
use base_redis::shared_with_bot::forget_server_at_once;
use base_security::secret_box;
use base_web::{limits::rate_limiter, request::JsonBody, response::Failure};
use base_writing::sent_values::{text, whole_in};
use entities_settings::guild_ai_key::{ActiveModel, Column, Entity, Model};
use form_shared::{save_in_row, sent_columns::checked, why_refused};
use guild_core::{access::InGuild, free_plan};

const MOST_KEYS: u64 = 10;

const ADDED: &str = "Clé API d’IA enregistrée";
const MODEL_CHANGED: &str = "Modèle d’une clé d’IA modifié";
const LIMITS_CHANGED: &str = "Plafonds d’une clé d’IA modifiés";
const REMOVED: &str = "Clé API d’IA supprimée";

/// The questions to the providers, by server.
static ASKED: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(10, 60));

#[derive(Deserialize)]
pub struct KeyInPath {
    pub key_id: String,
}

fn check_pace(guild_id: &str) -> Result<(), Failure> {
    if ASKED.is_allowed(guild_id) {
        return Ok(());
    }
    Err(Failure::because(
        StatusCode::TOO_MANY_REQUESTS,
        "api.ai_too_many_tries",
    ))
}

fn unknown_key() -> Failure {
    Failure::unknown("api.api_key_not_found")
}

/// The key `id`, when it is one of this server.
pub(crate) async fn key_of(db: &ADb, guild_id: &str, id: &str) -> Result<Model, Failure> {
    search!(Entity => Id eq id, GuildId eq guild_id)
        .first(db)
        .await?
        .ok_or_else(unknown_key)
}

/// Whether `key` may be one for the messages of Anthropic: that of an organisation's
/// administration can't write any.
fn may_be_of_anthropic(key: &str) -> bool {
    let is_allowed = |letter: u8| letter.is_ascii_alphanumeric() || b"_-".contains(&letter);
    key.strip_prefix("sk-ant-").is_some_and(|rest| {
        !rest.starts_with("admin")
            && (20..=300).contains(&rest.len())
            && rest.bytes().all(is_allowed)
    })
}

fn check_shape(provider: &str, key: &str) -> Result<(), Failure> {
    if provider == ANTHROPIC && !may_be_of_anthropic(key) {
        return Err(Failure::wrong("api.ai_key_shape_anthropic"));
    }
    if !(20..=300).contains(&key.len()) || !key.bytes().all(|letter| letter.is_ascii_graphic()) {
        return Err(Failure::wrong("api.ai_key_shape"));
    }
    Ok(())
}

fn unverified(why: &str) -> Failure {
    tracing::warn!(why, "clé d'IA impossible à vérifier");
    Failure::because(StatusCode::BAD_GATEWAY, "api.ai_key_unverified")
}

async fn enter_to_add(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(member)?;
    if free_plan::is_on(db, &member.guild_id).await? {
        let status = StatusCode::PAYMENT_REQUIRED;
        return Err(Failure::because(status, "api.ai_plan_needed"));
    }
    check_pace(&member.guild_id)
}

/// Refuses a key that can't be kept, then one its provider refuses.
async fn check_key(db: &ADb, guild_id: &str, provider: &str, key: &str) -> Result<(), Failure> {
    check_shape(provider, key)?;
    let saved = search!(Entity => GuildId eq guild_id).count(db).await?;
    if saved >= MOST_KEYS {
        return Err(Failure::wrong("api.ai_too_many_keys"));
    }
    match providers::models(provider, key).await {
        Ok(_) => Ok(()),
        Err(Unread::KeyRefused) => Err(Failure::wrong("api.ai_key_refused")),
        Err(Unread::Unavailable(why)) => Err(unverified(&why)),
    }
}

fn no_encryption() -> Failure {
    Failure::because(
        StatusCode::SERVICE_UNAVAILABLE,
        "api.encryption_unavailable",
    )
}

/// Saves the key `sent` from the page, `key` being the secret itself.
pub async fn add_sent(
    engine: &AEngine,
    member: &InGuild,
    mut sent: NewKey,
    key: &str,
    request: &Page,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let (guild_id, key) = (member.guild_id.as_str(), key.trim());
    enter_to_add(db, member).await?;
    let sealed = secret_box::seal(key);
    // Not fields: the member can't send them.
    sent.add_value("guild_id", guild_id)
        .add_value("key_enc", sealed.as_deref().unwrap_or_default());
    let form = checked(sent, request).await?;
    check_key(db, guild_id, &form.provider(), key).await?;
    if sealed.is_none() {
        return Err(no_encryption());
    }
    if let Err(form) = Box::pin(form.save(db)).await {
        return Err(why_refused(form.forms()));
    }
    note(db, member, ADDED).await;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// `POST /ai/keys`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    enter_to_add(db, &member).await?;
    let label = NewKey::kept_label(text(sent.get("label")));
    let label = label.ok_or_else(|| Failure::wrong(NewKey::LABEL_NEEDED))?;
    let provider = match sent.get("provider") {
        None => ANTHROPIC,
        provider => text(provider),
    };
    if !PROVIDERS.contains(&provider) {
        return Err(Failure::wrong(NewKey::PROVIDER_UNKNOWN));
    }
    let key = text(sent.get("apiKey"));
    check_key(db, guild_id, provider, key).await?;
    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        label: Set(label),
        provider: Set(provider.to_string()),
        key_enc: Set(secret_box::seal(key).ok_or_else(no_encryption)?),
        ..<ActiveModel as Default>::default()
    };
    row.insert(db).await?;
    note(db, &member, ADDED).await;
    answer(db, &member).await
}

/// The models the key `id` opens.
pub async fn models_of(db: &ADb, member: &InGuild, id: &str) -> Result<Vec<String>, Failure> {
    let guild_id = member.guild_id.as_str();
    enter(member)?;
    check_pace(guild_id)?;
    let saved = key_of(db, guild_id, id).await?;
    let key = secret_box::open(&saved.key_enc).filter(|key| !key.is_empty());
    let key = key.ok_or_else(|| Failure::wrong("api.ai_key_unreadable"))?;
    let read = providers::models(&saved.provider, &key).await;
    read.map_err(|why| match why {
        Unread::KeyRefused => unverified("clé refusée"),
        Unread::Unavailable(why) => unverified(&why),
    })
}

/// `GET /ai/keys/{key_id}/models`
pub async fn list_models(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(KeyInPath { key_id }): Path<KeyInPath>,
) -> Result<Response, Failure> {
    let models = models_of(&engine.db, &member, &key_id).await?;
    Ok(Json(json!({ "models": models })).into_response())
}

/// The key `id`, when the server chooses its model.
async fn key_with_model(db: &ADb, guild_id: &str, id: &str) -> Result<Model, Failure> {
    let key = key_of(db, guild_id, id).await?;
    if key.provider == ANTHROPIC {
        return Err(unknown_key());
    }
    Ok(key)
}

/// Saves the model `sent` from the page for the key `id`.
pub async fn save_model_sent(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
    mut sent: KeyModel,
    request: &Page,
) -> Result<Response, Failure> {
    enter(member)?;
    save_in_row(sent.forms_mut(), KeyModel::NAME, "id", id);
    let form = checked(sent, request).await?;
    key_with_model(&engine.db, &member.guild_id, id).await?;
    save(&engine.db, member, form, MODEL_CHANGED).await
}

/// The same for how many times it may be used.
pub async fn save_limits_sent(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
    mut sent: KeyLimits,
    request: &Page,
) -> Result<Response, Failure> {
    enter(member)?;
    save_in_row(sent.forms_mut(), KeyLimits::NAME, "id", id);
    let form = checked(sent, request).await?;
    key_of(&engine.db, &member.guild_id, id).await?;
    save(&engine.db, member, form, LIMITS_CHANGED).await
}

async fn save<F>(
    db: &ADb,
    member: &InGuild,
    form: ValidationForm<F>,
    action: &str,
) -> Result<Response, Failure>
where
    F: RuniqueForm + FormEntity<Entity = Entity>,
{
    if let Err(form) = Box::pin(form.save(db)).await {
        return Err(why_refused(form.forms()));
    }
    note(db, member, action).await;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// `PUT /ai/keys/{key_id}/model`
pub async fn change_model(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(KeyInPath { key_id }): Path<KeyInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(&member)?;
    let model = text(sent.get("model"));
    if !KeyModel::is_valid(model) {
        return Err(Failure::wrong(KeyModel::INVALID));
    }
    let key = key_with_model(db, &member.guild_id, &key_id).await?;
    let changes = ActiveModel {
        id: Unchanged(key.id),
        model: Set(Some(model.to_string())),
        ..<ActiveModel as Default>::default()
    };
    changes.update(db).await?;
    note(db, &member, MODEL_CHANGED).await;
    answer(db, &member).await
}

/// `PUT /ai/keys/{key_id}`
pub async fn change_limits(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(KeyInPath { key_id }): Path<KeyInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(&member)?;
    let limit = |name: &str, limits| {
        let limit = whole_in(&sent[name], &limits);
        limit.ok_or_else(|| Failure::wrong(KeyLimits::INVALID))
    };
    let hourly = limit("hourlyLimit", KeyLimits::HOURLY)?;
    let monthly = limit("monthlyLimit", KeyLimits::MONTHLY)?;
    let key = key_of(db, &member.guild_id, &key_id).await?;
    let changes = ActiveModel {
        id: Unchanged(key.id),
        hourly_limit: Set(hourly),
        monthly_limit: Set(monthly),
        ..<ActiveModel as Default>::default()
    };
    changes.update(db).await?;
    note(db, &member, LIMITS_CHANGED).await;
    answer(db, &member).await
}

/// Removes the key `id`; the modules that used it go back to what they usually use.
pub async fn forget(engine: &AEngine, member: &InGuild, id: &str) -> Result<(), Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    enter(member)?;
    let transaction = db.begin().await?;
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(id))
        .filter(Column::GuildId.eq(guild_id))
        .exec(&transaction)
        .await?;
    if removed.rows_affected == 0 {
        return Err(unknown_key());
    }
    choices::rewrite(&transaction, guild_id, |chosen| {
        chosen.retain(|_, choice| choice.as_str() != Some(id));
    })
    .await?;
    transaction.commit().await?;
    forget_server_at_once(engine, guild_id).await;
    note(db, member, REMOVED).await;
    Ok(())
}

/// `DELETE /ai/keys/{key_id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(KeyInPath { key_id }): Path<KeyInPath>,
) -> Result<Response, Failure> {
    forget(&engine, &member, &key_id).await?;
    answer(&engine.db, &member).await
}
