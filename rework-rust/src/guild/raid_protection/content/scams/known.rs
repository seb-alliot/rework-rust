//! What the traps of the servers already caught, on this server or on enough of them to hold
//! everywhere.
// Bot: scamDatasetService.ts, `findKnownScamDomain`, `findKnownScamText`.
use runique::prelude::*;
use runique::sea_orm::Condition;

use super::{addresses, domains, scam_words};
use base_security::crypto::sha256_hex;
use entities_protection::{scam_domain as domain, scam_text_sample as sample};

/// The domains of the text a trap caught, as they come. `data_id` is the server whose data
/// is used.
pub async fn known_domains(db: &ADb, data_id: &str, text: &str) -> Result<Vec<String>, DbErr> {
    let mut written: Vec<String> = addresses::suspicious_domains(text)
        .iter()
        .flat_map(|host| domains::with_parents(host))
        .map(str::to_string)
        .collect();
    if written.is_empty() {
        return Ok(written);
    }
    let known = domain::Entity::find()
        .select_only()
        .column(domain::Column::Domain)
        .filter(domain::Column::Domain.is_in(written.iter().map(String::as_str)))
        .filter(here_or_everywhere(domain::Column::GuildId, data_id))
        .into_tuple::<String>()
        .all(db)
        .await?;
    written.retain(|host| known.contains(host));
    Ok(written)
}

/// Whether the text is the copy of a scam already caught.
pub async fn is_known_text(db: &ADb, data_id: &str, text: &str) -> Result<bool, DbErr> {
    let Some(kept) = scam_words::what_stays(text) else {
        return Ok(false);
    };
    let count = sample::Entity::find()
        .filter(sample::Column::Fingerprint.eq(sha256_hex(&kept)))
        .filter(here_or_everywhere(sample::Column::GuildId, data_id))
        .count(db)
        .await?;
    Ok(count > 0)
}

fn here_or_everywhere(guild_id: impl ColumnTrait, data_id: &str) -> Condition {
    Condition::any()
        .add(guild_id.eq(data_id))
        .add(guild_id.is_null())
}
