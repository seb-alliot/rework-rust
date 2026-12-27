//! `/api/admin/activation-codes`: the codes that open Kotbo to a server.
//! Taking one back tells the server on Discord: it stays with the bot.
use runique::prelude::serde_json::{Value, json};
use runique::{
    axum::{
        body::Body,
        extract::FromRequest,
        http::{self, header::CONTENT_TYPE},
    },
    prelude::*,
    translation::{t, tf},
};

use base_database::whole_row::whole_row;
use base_security::crypto::random_bytes;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::iso_date,
    sent_values::{number, text},
};
use bot_administrators::{Admin, Decision, server_names};
use entities_kotbo_admin::activation_code::{ActiveModel, Column, Entity};
use entities_servers::guild;

const ALPHABET: &[u8; 36] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
/// The letters of a code, in three blocks of four.
const LETTERS: usize = 12;
/// Ten years: past them, an access without an end is better.
const LONGEST_MINUTES: i32 = 3650 * 24 * 60;
pub(crate) const PERMANENT: &str = "PERMANENT";

/// A code with the server that used it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedCode {
    #[serde(flatten)]
    code: Value,
    guild_name: Option<String>,
    access_expires_at: Option<String>,
    access_expired_at: Option<String>,
}

/// `GET /api/admin/activation-codes`: the latest first, each with the server
/// that used it and until when it is open.
pub async fn read(Extension(engine): Extension<AEngine>, _: Admin) -> Result<Response, Failure> {
    let db = &engine.db;
    let codes = Entity::find()
        .order_by_desc(Column::CreatedAt)
        .all(db)
        .await?;
    let used_by: HashSet<&str> = codes
        .iter()
        .filter_map(|code| code.used_by_guild_id.as_deref())
        .collect();
    type Access = (String, Option<NaiveDateTime>, Option<NaiveDateTime>);
    let accesses = async {
        if used_by.is_empty() {
            return Ok(Vec::<Access>::new());
        }
        guild::Entity::find()
            .select_only()
            .columns([
                guild::Column::Id,
                guild::Column::AccessExpiresAt,
                guild::Column::AccessExpiredAt,
            ])
            .filter(guild::Column::Id.is_in(used_by.iter().copied()))
            .into_tuple()
            .all(db)
            .await
    };
    let (accesses, names) =
        tokio::try_join!(accesses, server_names::names_of_servers(db, &used_by))?;
    let accesses: HashMap<String, (Option<NaiveDateTime>, Option<NaiveDateTime>)> = accesses
        .into_iter()
        .map(|(id, expires_at, expired_at)| (id, (expires_at, expired_at)))
        .collect();

    let codes: Vec<ListedCode> = codes
        .iter()
        .map(|code| {
            let server = code.used_by_guild_id.as_deref();
            let name = server.map(|id| match names.get(id) {
                Some(name) => name.clone(),
                None => format!("Serveur {id}"),
            });
            let (expires_at, expired_at) = server
                .and_then(|id| accesses.get(id).copied())
                .unwrap_or_default();
            ListedCode {
                code: whole_row(code),
                guild_name: name,
                access_expires_at: expires_at.as_ref().map(iso_date),
                access_expired_at: expired_at.as_ref().map(iso_date),
            }
        })
        .collect();
    Ok(Json(codes).into_response())
}

/// The access a code gives: its kind, and its length in minutes when it ends.
fn access_in(body: &Value) -> Result<(String, Option<i32>), Failure> {
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, why);
    let kind = body.get("accessType").and_then(Value::as_str);
    let kind = kind.unwrap_or(PERMANENT).to_uppercase();
    match kind.as_str() {
        PERMANENT => return Ok((kind, None)),
        "TRIAL" | "SUBSCRIPTION" => {}
        _ => return Err(refused(&t("api.access_type_invalid"))),
    }
    let minutes = minutes_in(body.get("durationMinutes"))?;
    Ok((kind, Some(minutes)))
}

/// The length of an access: a whole number of minutes, ten years at most.
pub(crate) fn minutes_in(sent: Option<&Value>) -> Result<i32, Failure> {
    let minutes = number(sent).filter(|minutes| {
        minutes.fract() == 0.0 && (1.0..=f64::from(LONGEST_MINUTES)).contains(minutes)
    });
    minutes.map(|minutes| minutes as i32).ok_or_else(|| {
        let longest = LONGEST_MINUTES.to_string();
        let why = tf("api.access_minutes_invalid", &[&longest]);
        Failure::refused(StatusCode::BAD_REQUEST, &why)
    })
}

/// `KB-XXXX-XXXX-XXXX`; `None` when the system gives nothing random.
fn new_code() -> Option<String> {
    let mut letters = String::with_capacity(LETTERS);
    while letters.len() < LETTERS {
        // The last values would make the first letters more frequent.
        let fair = random_bytes::<LETTERS>()?
            .into_iter()
            .filter(|byte| *byte < 252)
            .map(|byte| char::from(ALPHABET[usize::from(byte) % ALPHABET.len()]));
        letters.extend(fair.take(LETTERS - letters.len()));
    }
    Some(format!(
        "KB-{}-{}-{}",
        &letters[..4],
        &letters[4..8],
        &letters[8..]
    ))
}

/// `POST /api/admin/activation-codes`: `{ accessType?, durationMinutes?,
/// label? }`. Without a body, a code that never ends.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let kind = request.headers().get(CONTENT_TYPE);
    let is_json = kind
        .and_then(|kind| kind.to_str().ok())
        .is_some_and(|kind| kind.contains("application/json"));
    let body = if is_json {
        match JsonBody::from_request(request, &()).await {
            Ok(JsonBody(body)) => body,
            Err(refusal) => return Ok(refusal),
        }
    } else {
        Value::Null
    };
    let (access_type, minutes) = access_in(&body)?;
    let label = Some(text(body.get("label"))).filter(|label| !label.is_empty());
    let code = new_code().ok_or_else(|| {
        let why = t("api.activation_code_failed");
        Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why)
    })?;

    let added = ActiveModel {
        code: Set(code),
        created_by_id: Set(admin.session.user_id.clone()),
        is_active: Set(true),
        access_type: Set(access_type),
        duration_minutes: Set(minutes),
        label: Set(label.map(str::to_string)),
        ..Default::default()
    }
    .insert(db)
    .await?;

    let named = label.map_or_else(String::new, |label| format!(", « {label} »"));
    // The code itself stays out of the journal: it is enough to open a server.
    let decision = Decision {
        action: "activation_code.create",
        target_type: Some("activation_code"),
        target_id: Some(&added.id),
        summary: format!("Code d'activation créé ({}{named})", added.access_type),
        metadata: Some(json!({
            "accessType": added.access_type,
            "durationMinutes": added.duration_minutes,
        })),
    };
    admin.log(db, decision).await;
    Ok((StatusCode::CREATED, Json(whole_row(&added))).into_response())
}
