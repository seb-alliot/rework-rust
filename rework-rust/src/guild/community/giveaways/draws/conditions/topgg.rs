//! Whether a member voted for the bot on Top.gg.
use reqwest::Client;
use runique::prelude::*;

use base_database::db::now;
use base_discord::server_content::server;
use base_settings::text as setting;
use base_writing::sent_values::date_in;

static HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .timeout(Duration::from_secs(4))
        .build()
        .expect("the HTTP client can be built")
});

/// `None` when nobody can tell: without a token, or without an answer.
pub(in crate::draws) async fn has_voted(user_id: &str) -> Option<bool> {
    let token = setting("TOPGG_API_TOKEN")?;
    let version = setting("TOPGG_API_VERSION").unwrap_or_default();
    let is_first_version = version.trim().eq_ignore_ascii_case("v0");
    let asked = if is_first_version {
        ask_first_version(token.trim(), user_id).await
    } else {
        ask(token.trim(), user_id).await
    };
    asked.unwrap_or_else(|error| {
        tracing::warn!(error = %error.without_url(), "vote Top.gg illisible");
        None
    })
}

async fn ask(token: &str, user_id: &str) -> Result<Option<bool>, reqwest::Error> {
    #[derive(Deserialize)]
    struct Vote {
        expires_at: Option<String>,
    }

    let address = format!("https://top.gg/api/v1/projects/@me/votes/{user_id}?source=discord");
    let answer = HTTP.get(address).bearer_auth(token).send().await?;
    if answer.status() == StatusCode::NOT_FOUND {
        return Ok(Some(false));
    }
    if !answer.status().is_success() {
        return Ok(None);
    }
    let vote: Vote = answer.json().await?;
    let expires_at = vote.expires_at.as_deref().and_then(date_in);
    Ok(Some(expires_at.is_none_or(|at| at > now())))
}

async fn ask_first_version(token: &str, user_id: &str) -> Result<Option<bool>, reqwest::Error> {
    #[derive(Deserialize)]
    struct Vote {
        voted: Option<i64>,
    }

    let Ok(bot_id) = server::bot_id().await else {
        return Ok(None);
    };
    let address = format!("https://top.gg/api/bots/{bot_id}/check?userId={user_id}");
    let answer = HTTP
        .get(address)
        .header("Authorization", token)
        .send()
        .await?;
    if !answer.status().is_success() {
        return Ok(None);
    }
    let vote: Vote = answer.json().await?;
    Ok(Some(vote.voted == Some(1)))
}
