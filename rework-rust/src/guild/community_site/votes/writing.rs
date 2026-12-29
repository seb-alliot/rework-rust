//! The writes on the listings where the members vote, under `/votes`, by those who manage
//! the site.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::{ActiveValue::Unchanged, TransactionTrait},
    utils::aliases::ADb,
};

use super::providers::{Checked, Provider};
use crate::{
    SiteMember,
    document::sent::whole,
    forbidden, is_row_id, refused,
    sent_fields::{invalid_field, texts},
};
use base_database::{
    data_server::data_server,
    db::{now, short_id},
};
use base_security::{
    crypto::{hex, random_bytes},
    secret_box,
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::cut_text;
use entities_websites::site_vote_site::{ActiveModel, Column, Entity, Model};

const MOST_LISTINGS: usize = 12;
const LONGEST_LABEL: usize = 60;
const LONGEST_KEY: usize = 300;
/// Between two votes: from an hour to a week.
const COOLDOWNS: std::ops::RangeInclusive<i32> = 1..=168;

#[derive(Deserialize)]
pub struct ListingInPath {
    vote_site_id: String,
}

fn listing_missing() -> Failure {
    refused(StatusCode::NOT_FOUND, "vote_site_missing")
}

fn not_sealed() -> Failure {
    refused(StatusCode::INTERNAL_SERVER_ERROR, "internal")
}

/// The server whose listings the member manages: a network shares them.
async fn managed(db: &ADb, member: &SiteMember) -> Result<String, Failure> {
    if !member.manage {
        return Err(forbidden());
    }
    Ok(data_server(db, &member.guild_id).await)
}

async fn listing(db: &ADb, data_id: &str, id: &str) -> Result<Model, Failure> {
    if !is_row_id(id) {
        return Err(listing_missing());
    }
    let found = search!(Entity => Id eq id, GuildId eq data_id)
        .first(db)
        .await?;
    found.ok_or_else(listing_missing)
}

/// `POST /votes`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = managed(db, &member).await?;
    let Some(site) = &member.site else {
        return Err(refused(StatusCode::NOT_FOUND, "site_missing"));
    };
    let provider = sent["provider"].as_str().and_then(Provider::of);
    let provider = provider.ok_or_else(invalid_provider)?;
    let mut added = listing_in(&sent, provider, None)?;
    let count = search!(Entity => GuildId eq data_id.as_str())
        .count(db)
        .await?;
    let count = usize::try_from(count).unwrap_or(MOST_LISTINGS);
    if count >= MOST_LISTINGS {
        return Err(refused(StatusCode::CONFLICT, "too_many_vote_sites"));
    }

    added.id = Set(short_id());
    added.site_id = Set(site.id.clone());
    added.guild_id = Set(data_id);
    added.provider = Set(provider.key.to_string());
    added.sort_order = Set(count as i32);
    if provider.checked == Checked::Webhook {
        added.webhook_secret = Set(Some(new_secret()?));
    }
    let added = added.insert(db).await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": added.id }))).into_response())
}

/// `PATCH /votes/{vote_site_id}`: changes what was sent; its ranking site stays.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(ListingInPath { vote_site_id }): Path<ListingInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = managed(db, &member).await?;
    let saved = listing(db, &data_id, &vote_site_id).await?;
    let provider = Provider::of(&saved.provider).ok_or_else(invalid_provider)?;
    let mut changes = listing_in(&sent, provider, Some(&saved))?;
    changes.id = Unchanged(saved.id);
    changes.update(db).await?;
    Ok(done())
}

/// `POST /votes/{vote_site_id}/secret`: another secret for the ranking site to prove its
/// calls with.
pub async fn renew_secret(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(ListingInPath { vote_site_id }): Path<ListingInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = managed(db, &member).await?;
    let saved = listing(db, &data_id, &vote_site_id).await?;
    let provider = Provider::of(&saved.provider);
    if !provider.is_some_and(|provider| provider.checked == Checked::Webhook) {
        return Err(invalid_provider());
    }
    let changes = ActiveModel {
        id: Unchanged(saved.id),
        webhook_secret: Set(Some(new_secret()?)),
        ..Default::default()
    };
    changes.update(db).await?;
    Ok(done())
}

/// `DELETE /votes/{vote_site_id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(ListingInPath { vote_site_id }): Path<ListingInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = managed(db, &member).await?;
    Entity::delete_many()
        .filter(Column::Id.eq(vote_site_id))
        .filter(Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    Ok(done())
}

/// `POST /votes/reorder`: `ids`, the listings in their order.
pub async fn reorder(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = managed(db, &member).await?;
    let ids = texts(&sent["ids"], MOST_LISTINGS).ok_or_else(invalid_field)?;
    let transaction = db.begin().await?;
    for (place, id) in (0..).zip(ids) {
        Entity::update_many()
            .set(ActiveModel {
                sort_order: Set(place),
                updated_at: Set(now()),
                ..Default::default()
            })
            .filter(Column::Id.eq(id))
            .filter(Column::GuildId.eq(data_id.as_str()))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(done())
}

fn done() -> Response {
    Json(json!({ "ok": true })).into_response()
}

fn invalid_provider() -> Failure {
    refused(StatusCode::BAD_REQUEST, "invalid_provider")
}

fn new_secret() -> Result<String, Failure> {
    let secret = random_bytes::<24>().map(|bytes| hex(&bytes));
    let sealed = secret.and_then(|secret| secret_box::seal(&secret));
    sealed.ok_or_else(not_sealed)
}

/// What `sent` makes of a listing of `provider`; what isn't sent stays as `saved`, or as
/// the ranking site usually is.
fn listing_in(
    sent: &Value,
    provider: &Provider,
    saved: Option<&Model>,
) -> Result<ActiveModel, Failure> {
    let address = match sent.get("voteUrl") {
        Some(address) => address.as_str(),
        None => saved.map(|saved| saved.vote_url.as_str()),
    };
    let address = address.and_then(|address| provider.address(address));
    let address = address.ok_or_else(|| refused(StatusCode::BAD_REQUEST, "invalid_vote_url"))?;

    let label = sent["label"].as_str().unwrap_or_default().trim();
    let label = match saved {
        _ if !label.is_empty() => cut_text(label, LONGEST_LABEL),
        Some(saved) => &saved.label,
        None => provider.label,
    };
    let key = if provider.checked == Checked::Webhook {
        None
    } else {
        let saved = saved.and_then(|saved| saved.verification_key.clone());
        Some(key_in(sent, provider, &address, saved)?)
    };
    let cooldown = match (sent.get("cooldownHours"), saved) {
        (Some(hours), _) => whole(hours, COOLDOWNS, provider.cooldown_hours),
        (None, Some(saved)) => saved.cooldown_hours,
        (None, None) => provider.cooldown_hours,
    };
    let enabled = sent["enabled"].as_bool();
    Ok(ActiveModel {
        label: Set(label.to_string()),
        vote_url: Set(address.to_string()),
        verification_key: Set(key),
        cooldown_hours: Set(cooldown),
        enabled: Set(enabled.unwrap_or(saved.is_none_or(|saved| saved.enabled))),
        ..Default::default()
    })
}

/// The sealed key Kotbo asks the ranking site with: the one sent, else the one `saved`
/// unless `null` removes it, else the number of the server its address holds.
fn key_in(
    sent: &Value,
    provider: &Provider,
    address: &reqwest::Url,
    saved: Option<String>,
) -> Result<String, Failure> {
    let written = sent.get("verificationKey");
    let typed = written.and_then(Value::as_str).unwrap_or_default().trim();
    if !typed.is_empty() {
        return secret_box::seal(cut_text(typed, LONGEST_KEY)).ok_or_else(not_sealed);
    }
    if let Some(saved) = saved.filter(|_| !written.is_some_and(Value::is_null)) {
        return Ok(saved);
    }
    let found = provider.server_in(address);
    let found = found.ok_or_else(|| refused(StatusCode::BAD_REQUEST, "vote_key_required"))?;
    secret_box::seal(&found).ok_or_else(not_sealed)
}
