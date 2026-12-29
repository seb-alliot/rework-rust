//! `GET /api/verify/callback`: where Discord sends back who signed in to prove who they
//! are. The page of the verification then says what came out of it.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use runique::{
    prelude::{serde_json::Value, *},
    serde::de::DeserializeOwned,
};

use super::{
    completion::complete,
    discord_proof, pending,
    verification_sign_in::{page_of, return_address, sent_to},
    visitor_answers::described_device,
};
use base_discord::{DiscordError, requests::oauth};
use base_settings::SETTINGS;
use base_web::{request::VisitorIp, response::Failure};

#[derive(Deserialize)]
pub struct Answered {
    #[serde(default)]
    code: String,
    #[serde(default)]
    state: String,
}

/// What `verification_sign_in` sent along.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct State {
    guild_id: String,
    token: String,
    client_info: Option<String>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    ip: VisitorIp,
    Query(answered): Query<Answered>,
) -> Result<Response, Failure> {
    let without_link = |error: &str| {
        let page = format!("{}/verify?error={error}", SETTINGS.dashboard_url);
        sent_to(&page)
    };
    if answered.code.is_empty() || answered.state.is_empty() {
        return without_link("missing_params");
    }
    let Some(state) = written_in::<State>(&answered.state) else {
        return without_link("invalid_state");
    };
    let said = match outcome(&engine, &answered.code, &state, ip).await {
        Ok(said) => said,
        Err(error) => {
            tracing::error!(?error, "retour de Discord d'une vérification en échec");
            "error=internal".to_string()
        }
    };
    sent_to(&page_of(&state.guild_id, &state.token, &said))
}

/// What the address of the page says.
async fn outcome(
    engine: &AEngine,
    code: &str,
    state: &State,
    ip: VisitorIp,
) -> Result<String, Failure> {
    let failed = |why: &str| Ok(format!("error={why}"));
    let pending = pending::of_token(&engine.db, &state.token).await?;
    let Some(asked) = pending.filter(|pending| pending.guild_id == state.guild_id) else {
        return failed("expired");
    };
    if !SETTINGS.missing_for_config().is_empty() || SETTINGS.discord_client_secret.is_empty() {
        return failed("oauth_config");
    }
    let tokens = match oauth::exchange_from(code, &return_address()).await {
        Ok(tokens) => tokens,
        Err(DiscordError::Refused(_)) => return failed("oauth_failed"),
        Err(error) => return Err(error.into()),
    };
    let ip = ip.0.map(|ip| ip.to_string());
    let Some(mut proof) = discord_proof::read(&tokens.access_token, &asked.level, ip).await? else {
        return failed("user_fetch");
    };
    proof.device = state
        .client_info
        .as_deref()
        .and_then(device_in)
        .and_then(described_device);
    let completed = complete(engine, asked, proof).await?;
    let result = URL_SAFE_NO_PAD.encode(serde_json::to_string(&completed)?);
    Ok(format!("result={result}"))
}

fn written_in<T: DeserializeOwned>(encoded: &str) -> Option<T> {
    let written = URL_SAFE_NO_PAD.decode(encoded.trim_end_matches('=')).ok()?;
    serde_json::from_slice(&written).ok()
}

/// The device, as the page writes it, its text escaped for an address or not.
fn device_in(encoded: &str) -> Option<Value> {
    let written = URL_SAFE_NO_PAD.decode(encoded.trim_end_matches('=')).ok()?;
    let written = String::from_utf8(written).ok()?;
    let unescaped = runique::urlencoding::decode(&written).ok();
    unescaped
        .and_then(|text| serde_json::from_str(&text).ok())
        .or_else(|| serde_json::from_str(&written).ok())
}
