//! What Discord says of who signed in, as much as the level of the verification asks.
use runique::prelude::{serde_json::Value, *};

use super::completion::Proof;
use base_discord::{DiscordError, requests::oauth};
use entities_protection::security_verification::VerificationLevel;

/// `None` when Discord refuses the token.
pub(super) async fn read(
    access_token: &str,
    level: &VerificationLevel,
    ip: Option<String>,
) -> Result<Option<Proof>, DiscordError> {
    let account = match oauth::own_account(access_token).await {
        Ok(account) => account,
        Err(DiscordError::Refused(_)) => return Ok(None),
        Err(error) => return Err(error),
    };
    let Some(discord_id) = account["id"].as_str().map(str::to_string) else {
        return Ok(None);
    };
    let (connections, servers) = if *level == VerificationLevel::High {
        tokio::join!(
            oauth::own_connections(access_token),
            oauth::own_servers(access_token),
        )
    } else {
        (Ok(Value::Null), Ok(Value::Null))
    };
    let email = account["email"].as_str().filter(|email| !email.is_empty());
    Ok(Some(Proof {
        discord_id,
        ip,
        device: None,
        email: email.map(str::to_string),
        connections: kept(connections, "comptes liés"),
        servers: kept(servers, "serveurs"),
        account: Some(account),
    }))
}

/// The verification goes on without what Discord doesn't give.
fn kept(answer: Result<Value, DiscordError>, what: &str) -> Option<Value> {
    match answer {
        Ok(Value::Null) => None,
        Ok(answer) => Some(answer),
        Err(error) => {
            tracing::error!(%error, what, "vérification : Discord n'a pas tout donné");
            None
        }
    }
}
