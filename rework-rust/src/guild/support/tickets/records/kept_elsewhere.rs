//! The copy of the transcripts in the storage of the server, any that speaks S3: AWS,
//! Cloudflare R2, Backblaze B2, `MinIO`. Sent once: the dashboard shows the last failure.
// Bot: ticketTranscriptStorageService.ts, s3SigV4.ts.
use reqwest::Url;
use runique::{
    hmac::{Hmac, KeyInit, Mac},
    prelude::{
        serde_json::{self, Value},
        *,
    },
    sea_orm::ExprTrait,
    urlencoding,
};

use crate::cycle::finding::home_of;
use base_database::{data_server::data_server_of, db::now};
use base_security::{
    crypto::{hex, sha256_hex},
    secret_box,
};
use base_writing::sent_values::cut_text;
use entities_support::{
    ticket,
    ticket_transcript_storage::{ActiveModel, Column, Entity, Model},
    transcript,
};
use guild_core::free_plan;
use guild_outgoing_webhooks::put_plain;

const PATIENCE: Duration = Duration::from_secs(30);
/// Past that, in bytes, the transcript isn't copied.
const LONGEST: usize = 25 * 1024 * 1024;
/// What the database keeps of a failure.
const LONGEST_FAILURE: usize = 200;

const JSON: &str = "application/json";

/// [`copy`] behind the scenes: who writes a transcript doesn't wait for the storage.
pub fn copy_later(db: &ADb, guild_id: &str, ticket_id: &str, transcript_id: &str) {
    let db = db.clone();
    let ids = [guild_id, ticket_id, transcript_id].map(str::to_string);
    tokio::spawn(async move {
        let [guild_id, ticket_id, transcript_id] = &ids;
        if let Err(error) = copy(&db, guild_id, ticket_id, transcript_id).await {
            tracing::error!(%error, guild_id, transcript_id, "transcription non copiée");
        }
    });
}

/// Copies the transcript of the ticket, when its server has a storage and its plan allows
/// one. `guild_id`, the server of the channel, only counts for a ticket deleted since. A
/// failure of the storage is kept for the dashboard.
// Bot: looked for the storage of the server of the channel: nothing was copied of a ticket
// kept on the server of the staff.
async fn copy(db: &ADb, guild_id: &str, ticket_id: &str, transcript_id: &str) -> Result<(), DbErr> {
    let ticket = search!(ticket::Entity => Id eq ticket_id).first(db).await?;
    let home = ticket.as_ref().map_or(guild_id, home_of);
    let data_id = data_server_of(db, home, Entity).await;
    let storage = search!(Entity => GuildId eq data_id, Enabled eq true)
        .first(db)
        .await?;
    let Some(storage) = storage else {
        return Ok(());
    };
    if free_plan::is_on(db, home).await? {
        return Ok(());
    }
    let written = search!(transcript::Entity => Id eq transcript_id)
        .into_select()
        .select_only()
        .columns([transcript::Column::Data, transcript::Column::CreatedAt])
        .into_tuple::<(Option<Value>, NaiveDateTime)>()
        .one(db)
        .await?;
    let Some((data, written_at)) = written else {
        return Ok(());
    };

    let path = path_of(&storage, ticket_id, transcript_id, written_at);
    match send(&storage, &path, &data.unwrap_or_default()).await {
        Ok(()) => count(db, &storage.guild_id).await,
        Err(why) => {
            tracing::warn!(guild_id = %storage.guild_id, transcript_id, why, "transcription non copiée");
            note_failure(db, &storage.guild_id, &why).await
        }
    }
}

/// `/bucket/prefix/2026/12/ticket-<ticket>-<transcript>.json`, written as it is signed.
fn path_of(
    storage: &Model,
    ticket_id: &str,
    transcript_id: &str,
    written_at: NaiveDateTime,
) -> String {
    let mut path = format!("/{}", storage.bucket);
    let month = written_at.format("%Y/%m");
    let name = format!(
        "{}/{month}/ticket-{ticket_id}-{transcript_id}.json",
        storage.prefix
    );
    for part in name.split('/').filter(|part| !part.is_empty()) {
        path.push('/');
        path.push_str(&urlencoding::encode(part));
    }
    path
}

/// The error is what the dashboard shows.
async fn send(storage: &Model, path: &str, data: &Value) -> Result<(), String> {
    let body = serde_json::to_string(data).map_err(|error| error.to_string())?;
    if body.len() > LONGEST {
        return Err("Transcription trop volumineuse.".to_string());
    }
    let secret = secret_box::open(&storage.secret_key_enc).filter(|secret| !secret.is_empty());
    let secret = secret.ok_or("Clé secrète illisible.")?;
    let url = Url::parse(&storage.endpoint).ok();
    let host = url.as_ref().and_then(Url::host_str);
    let host = host.ok_or("Adresse invalide.")?;

    let headers = signed(storage, &secret, (host, path), &body);
    let address = format!("{}{path}", storage.endpoint.trim_end_matches('/'));
    let status = put_plain(&address, &headers, body, PATIENCE).await?;
    match status.as_u16() {
        200..300 => Ok(()),
        403 => Err("HTTP 403 : clés ou droits refusés.".to_string()),
        404 => Err("HTTP 404 : bucket introuvable.".to_string()),
        other => Err(format!("HTTP {other}")),
    }
}

/// The headers of the request, with the signature AWS calls « Version 4 ».
fn signed(
    storage: &Model,
    secret: &str,
    (host, path): (&str, &str),
    body: &str,
) -> [(&'static str, String); 4] {
    // In the order of the alphabet, as they are signed.
    const SIGNED: &str = "content-type;host;x-amz-content-sha256;x-amz-date";

    let at = now().format("%Y%m%dT%H%M%SZ").to_string();
    let day = &at[..8];
    let digest = sha256_hex(body);
    let region = storage.region.as_str();
    let request = format!(
        "PUT\n{path}\n\ncontent-type:{JSON}\nhost:{host}\nx-amz-content-sha256:{digest}\nx-amz-date:{at}\n\n{SIGNED}\n{digest}"
    );
    let scope = format!("{day}/{region}/s3/aws4_request");
    let to_sign = format!("AWS4-HMAC-SHA256\n{at}\n{scope}\n{}", sha256_hex(&request));

    let first = format!("AWS4{secret}").into_bytes();
    let key = [day, region, "s3", "aws4_request"]
        .into_iter()
        .fold(first, |key, part| keyed(&key, part));
    let signature = hex(&keyed(&key, &to_sign));
    let by = &storage.access_key_id;
    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={by}/{scope}, SignedHeaders={SIGNED}, Signature={signature}"
    );
    [
        ("content-type", JSON.to_string()),
        ("x-amz-content-sha256", digest),
        ("x-amz-date", at),
        ("authorization", authorization),
    ]
}

fn keyed(key: &[u8], text: &str) -> Vec<u8> {
    let mut hmac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC takes a key of any length");
    hmac.update(text.as_bytes());
    hmac.finalize().into_bytes().to_vec()
}

async fn count(db: &ADb, guild_id: &str) -> Result<(), DbErr> {
    Entity::update_many()
        .set(ActiveModel {
            last_ok_at: Set(Some(now())),
            last_error: Set(None),
            last_error_at: Set(None),
            updated_at: Set(now()),
            ..<ActiveModel as Default>::default()
        })
        .col_expr(
            Column::ArchivedCount,
            Expr::col(Column::ArchivedCount).add(1),
        )
        .filter(Column::GuildId.eq(guild_id))
        .exec(db)
        .await?;
    Ok(())
}

async fn note_failure(db: &ADb, guild_id: &str, why: &str) -> Result<(), DbErr> {
    Entity::update_many()
        .set(ActiveModel {
            last_error: Set(Some(cut_text(why, LONGEST_FAILURE).to_string())),
            last_error_at: Set(Some(now())),
            updated_at: Set(now()),
            ..<ActiveModel as Default>::default()
        })
        .filter(Column::GuildId.eq(guild_id))
        .exec(db)
        .await?;
    Ok(())
}
