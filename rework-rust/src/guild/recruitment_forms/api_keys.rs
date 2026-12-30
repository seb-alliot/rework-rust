//! The key a Google form signs its answers with. Only its SHA-256 is kept:
//! the key itself is given once, when it is made.
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{prelude::*, translation::t};

use super::{Doing, FOR_GOOGLE, FormInPath, enter, form_of, not_found, refused};
use base_redis::shared_with_bot::forget_server_at_once;
use base_security::crypto::{hex, random_bytes, sha256_hex};
use base_web::response::Failure;
use entities_questionnaires::recruitment_form as form;
use entities_team::{api_key, staff_member};
use guild_core::{access::Own, network::data_server_of};

/// What a key may do: receive the answers of a form.
const PERMISSIONS: [&str; 2] = ["recruitment:submit", "recruitment:webhook"];

/// A key just made.
pub struct NewKey {
    pub id: String,
    /// The key itself, shown once.
    pub secret: String,
    /// What stays shown of it: its first and last characters.
    pub shown: String,
}

/// The staff member a key is made in the name of: the member, else any of the
/// server's staff, since a key belongs to one. `None` on a server without staff.
pub async fn author(db: &ADb, guild_id: &str, user_id: &str) -> Result<Option<String>, DbErr> {
    let data_id = data_server_of(db, guild_id, staff_member::Entity).await;
    let own = search!(staff_member::Entity => GuildId eq data_id.as_str(), UserId eq user_id)
        .into_select()
        .select_only()
        .column(staff_member::Column::Id)
        .into_tuple::<String>()
        .one(db)
        .await?;
    if own.is_some() {
        return Ok(own);
    }
    search!(staff_member::Entity => GuildId eq data_id, asc CreatedAt)
        .into_select()
        .select_only()
        .column(staff_member::Column::Id)
        .into_tuple::<String>()
        .one(db)
        .await
}

/// Makes the key of the form `form_name`, on the server the answers are sent
/// to.
pub async fn add(
    transaction: &DatabaseTransaction,
    guild_id: &str,
    author: &str,
    form_name: &str,
) -> Result<NewKey, Failure> {
    let secret = random_bytes::<32>()
        .map(|bytes| hex(&bytes))
        .ok_or_else(|| {
            refused(
                StatusCode::INTERNAL_SERVER_ERROR,
                "api.recruitment_key_unavailable",
            )
        })?;
    let shown = format!("{}...{}", &secret[..4], &secret[secret.len() - 4..]);
    let key = api_key::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        created_by_user_id: Set(author.to_string()),
        key_hash: Set(sha256_hex(&secret)),
        display_key: Set(shown.clone()),
        name: Set(format!("API Key for {form_name}")),
        permissions: Set(Some(PERMISSIONS.map(String::from).to_vec())),
        is_active: Set(true),
        ..Default::default()
    }
    .insert(transaction)
    .await?;
    Ok(NewKey {
        id: key.id,
        secret,
        shown,
    })
}

/// Removes a key, already gone or not.
pub async fn forget(transaction: &DatabaseTransaction, key_id: &str) -> Result<(), DbErr> {
    api_key::Entity::delete_many()
        .filter(api_key::Column::Id.eq(key_id))
        .exec(transaction)
        .await?;
    Ok(())
}

/// `POST /recruitment/forms/{form_id}/regenerate-key`: a new key for a form
/// made for Google Forms. The former one stops working at once.
pub async fn regenerate(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(FormInPath { form_id }): Path<FormInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Writing).await?;
    let author = author(db, &member.guild_id, &member.session.user_id)
        .await?
        .ok_or_else(|| refused(StatusCode::FORBIDDEN, "api.recruitment_key_no_staff"))?;

    // The former key goes and the new one comes together: the form never ends
    // up without any, nor with two.
    let transaction = db.begin().await?;
    let (name, structure, former) = form_of(&data_id, &form_id)
        .select_only()
        .columns([
            form::Column::Name,
            form::Column::Structure,
            form::Column::ApiKeyId,
        ])
        .lock(sea_query::LockType::NoKeyUpdate)
        .into_tuple::<(String, Value, Option<String>)>()
        .one(&transaction)
        .await?
        .ok_or_else(not_found)?;
    if structure["type"] != FOR_GOOGLE {
        return Err(Failure::refused(
            StatusCode::BAD_REQUEST,
            &t("api.recruitment_key_google_only"),
        ));
    }
    if let Some(former) = former.as_deref() {
        forget(&transaction, former).await?;
    }
    let key = add(&transaction, &member.guild_id, &author, &name).await?;
    let form = form::ActiveModel {
        id: Set(form_id),
        api_key_id: Set(Some(key.id)),
        ..Default::default()
    };
    form.update(&transaction).await?;
    transaction.commit().await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "apiKey": key.secret, "displayKey": key.shown })).into_response())
}
