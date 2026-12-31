//! What a member writes on the website of a server, checked before anyone reads
//! it: the scams the traps of the servers caught, then how toxic AegisAI finds
//! it on a server that turned it on. AegisAI out of reach refuses nothing: the
//! site doesn't fall with it.
mod toxicity;

use runique::prelude::*;

use guild_core::network::data_server;
use guild_raid_protection::content::scams::{is_known_text, known_domains};

/// Why `text` can't be shown, as the comments of a site keep it:
/// `scam_link:{domain}`, `scam_text` or `toxicity:{score}`. `None` for one that
/// can.
pub async fn verdict(db: &ADb, guild_id: &str, text: &str) -> Result<Option<String>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    if let Some(domain) = known_domains(db, &data_id, text).await?.first() {
        return Ok(Some(format!("scam_link:{domain}")));
    }
    if is_known_text(db, &data_id, text).await? {
        return Ok(Some("scam_text".to_string()));
    }
    let score = toxicity::over_the_limit(db, &data_id, text).await?;
    Ok(score.map(|score| format!("toxicity:{score}")))
}
