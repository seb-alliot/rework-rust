//! What a member writes on the website of a server, checked before anyone reads
//! it: the scams the traps of the servers caught, then how toxic AegisAI finds
//! it on a server that turned it on. AegisAI out of reach refuses nothing: the
//! site doesn't fall with it.
mod addresses;
mod scam_words;
mod toxicity;

use runique::sea_orm::Condition;
use runique::{prelude::*, utils::aliases::ADb};

use base_security::crypto::sha256_hex;
use entities_protection::{scam_domain as domain, scam_text_sample as sample};
use guild_core::network::data_server;

/// Why `text` can't be shown, as the comments of a site keep it:
/// `scam_link:{domain}`, `scam_text` or `toxicity:{score}`. `None` for one that
/// can.
pub async fn verdict(db: &ADb, guild_id: &str, text: &str) -> Result<Option<String>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    if let Some(domain) = known_domain(db, &data_id, text).await? {
        return Ok(Some(format!("scam_link:{domain}")));
    }
    if is_known_text(db, &data_id, text).await? {
        return Ok(Some("scam_text".to_string()));
    }
    let score = toxicity::over_the_limit(db, &data_id, text).await?;
    Ok(score.map(|score| format!("toxicity:{score}")))
}

/// The first domain of the text a trap caught, on this server or on enough of
/// them to hold everywhere.
async fn known_domain(db: &ADb, data_id: &str, text: &str) -> Result<Option<String>, DbErr> {
    let written: Vec<String> = addresses::suspicious_domains(text)
        .iter()
        .flat_map(|host| addresses::with_parents(host))
        .map(str::to_string)
        .collect();
    if written.is_empty() {
        return Ok(None);
    }
    let known = domain::Entity::find()
        .select_only()
        .column(domain::Column::Domain)
        .filter(domain::Column::Domain.is_in(written.iter().map(String::as_str)))
        .filter(here_or_everywhere(domain::Column::GuildId, data_id))
        .into_tuple::<String>()
        .all(db)
        .await?;
    Ok(written.into_iter().find(|host| known.contains(host)))
}

/// Whether the text is the copy of a scam already caught.
async fn is_known_text(db: &ADb, data_id: &str, text: &str) -> Result<bool, DbErr> {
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
