//! What a scam leaves behind: its domains and its words are known from then on, on this
//! server, then on all of them once enough servers saw them.
// Bot: scamDatasetService.ts, `recordScamSignals`.
use runique::prelude::*;
use sea_query::OnConflict;

use super::{
    addresses::{suspicious_domains, unmasked},
    scam_words::what_stays,
    signals,
};
use crate::content::ENOUGH_SERVERS;
use base_database::{data_server::data_server, db::now};
use base_security::crypto::sha256_hex;
use base_writing::sent_values::cut_text;
use entities_protection::{scam_domain as domain, scam_text_sample as sample};

/// Read in a picture, `w.to` or `m.in` are misread words more than domains.
const SHORTEST_READ_NAME: usize = 4;
const LEAST_SIGNALS: usize = 2;
const LONGEST_KEPT_TEXT: usize = 1000;

/// Where the text of a scam was found.
#[derive(Clone, Copy, PartialEq)]
pub enum WrittenIn {
    /// The channel that traps spam bots.
    Trap,
    Picture,
}

impl WrittenIn {
    fn as_str(self) -> &'static str {
        match self {
            Self::Trap => "HONEYPOT",
            Self::Picture => "OCR",
        }
    }
}

/// The words of a scam, as they are kept.
struct Words {
    fingerprint: String,
    sample: String,
    signals: Vec<String>,
    domains: Vec<String>,
}

/// Keeps the domains and the words of a scam; `false` when nothing in the text is worth it:
/// spam bots also write « hello ».
pub async fn record(db: &ADb, guild_id: &str, text: &str, source: WrittenIn) -> bool {
    let data_id = data_server(db, guild_id).await;
    let mut domains = suspicious_domains(text);
    if source == WrittenIn::Picture {
        domains.retain(|host| {
            let name = host.split('.').next().unwrap_or_default();
            name.len() >= SHORTEST_READ_NAME
        });
    }
    let mut is_recorded = false;
    for host in &domains {
        match record_domain(db, &data_id, host, source).await {
            Ok(()) => is_recorded = true,
            Err(error) => {
                tracing::error!(%error, guild_id, host, "domaine d'arnaque non enregistré");
            }
        }
    }
    let signals = signals::all_in(text);
    let Some(kept) = what_stays(text) else {
        return is_recorded;
    };
    if signals.len() < LEAST_SIGNALS && domains.is_empty() {
        return is_recorded;
    }
    let words = Words {
        fingerprint: sha256_hex(&kept),
        sample: kept,
        signals,
        domains,
    };
    match record_words(db, &data_id, words, source).await {
        Ok(()) => true,
        Err(error) => {
            tracing::error!(%error, guild_id, "texte d'arnaque non enregistré");
            is_recorded
        }
    }
}

/// The text read in a picture as it is kept beside it: its domains and its amounts stay.
pub fn kept_text(text: &str) -> Option<String> {
    let text = unmasked(text);
    let words: Vec<&str> = text.split_whitespace().collect();
    let words = words.join(" ");
    let kept = cut_text(&words, LONGEST_KEPT_TEXT);
    (!kept.is_empty()).then(|| kept.to_string())
}

/// Counted once more when it is known already.
async fn record_domain(
    db: &ADb,
    data_id: &str,
    host: &str,
    source: WrittenIn,
) -> Result<(), DbErr> {
    let row = |guild_id: Option<&str>, source: &str| domain::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild_id.map(str::to_string)),
        domain: Set(host.to_string()),
        source: Set(source.to_string()),
        hits: Set(1),
        first_seen_at: Set(now()),
        last_seen_at: Set(now()),
    };
    let hits = Expr::col((domain::Entity, domain::Column::Hits));
    let seen_again = OnConflict::columns([domain::Column::GuildId, domain::Column::Domain])
        .value(domain::Column::Hits, one_more(hits))
        .update_column(domain::Column::LastSeenAt)
        .to_owned();
    domain::Entity::insert(row(Some(data_id), source.as_str()))
        .on_conflict(seen_again)
        .exec_without_returning(db)
        .await?;

    let servers = search!(domain::Entity => Domain eq host, GuildId not_null)
        .count(db)
        .await?;
    if servers < ENOUGH_SERVERS {
        return Ok(());
    }
    let shared = domain::Entity::insert(row(None, PROMOTED))
        .on_conflict(OnConflict::new().do_nothing().to_owned())
        .exec_without_returning(db)
        .await?;
    if shared > 0 {
        tracing::info!(host, servers, "domaine refusé sur tous les serveurs");
    }
    Ok(())
}

/// What every server knows, once enough of them saw it.
const PROMOTED: &str = "PROMOTED";

async fn record_words(
    db: &ADb,
    data_id: &str,
    words: Words,
    source: WrittenIn,
) -> Result<(), DbErr> {
    let row = |guild_id: Option<&str>, source: &str| sample::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild_id.map(str::to_string)),
        fingerprint: Set(words.fingerprint.clone()),
        sample: Set(words.sample.clone()),
        signals: Set(Some(words.signals.clone())),
        domains: Set(Some(words.domains.clone())),
        source: Set(source.to_string()),
        hits: Set(1),
        first_seen_at: Set(now()),
        last_seen_at: Set(now()),
    };
    let hits = Expr::col((sample::Entity, sample::Column::Hits));
    let seen_again = OnConflict::columns([sample::Column::GuildId, sample::Column::Fingerprint])
        .value(sample::Column::Hits, one_more(hits))
        .update_column(sample::Column::LastSeenAt)
        .to_owned();
    sample::Entity::insert(row(Some(data_id), source.as_str()))
        .on_conflict(seen_again)
        .exec_without_returning(db)
        .await?;

    let fingerprint = words.fingerprint.as_str();
    let servers = search!(sample::Entity => Fingerprint eq fingerprint, GuildId not_null)
        .count(db)
        .await?;
    if servers < ENOUGH_SERVERS {
        return Ok(());
    }
    let shared = sample::Entity::insert(row(None, PROMOTED))
        .on_conflict(OnConflict::new().do_nothing().to_owned())
        .exec_without_returning(db)
        .await?;
    if shared > 0 {
        tracing::info!(servers, "texte d'arnaque refusé sur tous les serveurs");
    }
    Ok(())
}

fn one_more(hits: Expr) -> Expr {
    use runique::sea_orm::ExprTrait;

    hits.add(1)
}
