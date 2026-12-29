//! What the page of a verification asks: `GET /api/verify/{guild_id}/{token}`, and
//! `POST` on its `/captcha` and `/complete`. The link stands for the member: nobody has to
//! be signed in.
// Bot: api/hono/routes/verification.ts.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{Lang, t},
};

use super::{
    captcha,
    completion::{Completed, Proof, complete},
    discord_proof, pending,
};
use base_discord::server_content::server;
use base_discord_people::identities::icon_of;
use base_web::{
    request::{JsonBody, VisitorIp},
    response::Failure,
};
use base_writing::{format::iso_date, sent_values::length};
use entities_protection::security_verification::{Model, VerificationLevel};
use entities_servers::guild;

const BLURPLE: &str = "#5865F2";
const DEFAULT_TITLE: &str = "bot.x2_ih_verif_default_title";

#[derive(Deserialize)]
pub struct LinkInPath {
    guild_id: String,
    token: String,
}

impl LinkInPath {
    async fn verification(&self, engine: &AEngine) -> Result<Model, Failure> {
        let pending = pending::of_token(&engine.db, &self.token).await?;
        pending
            .filter(|pending| pending.guild_id == self.guild_id)
            .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.verify_session_ended"))
    }
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Path(link): Path<LinkInPath>,
) -> Result<Response, Failure> {
    let asked = link.verification(&engine).await?;
    let look: Option<(String, String)> = guild::Entity::find_by_id(asked.guild_id.as_str())
        .select_only()
        .columns([
            guild::Column::VerificationEmbedTitle,
            guild::Column::VerificationEmbedColor,
        ])
        .into_tuple()
        .one(&engine.db)
        .await?;
    let (title, color) = look.unwrap_or_default();
    let server = server::server(&asked.guild_id).await?;
    let server = (*server).as_ref();
    // The usual title is Kotbo's text, not the server's: it follows the visitor.
    let is_own = !title.is_empty() && title != Lang::from("fr").get(DEFAULT_TITLE);
    let is_captcha = asked.level == VerificationLevel::Link;
    let answer = json!({
        "guildId": asked.guild_id,
        "userId": asked.user_id,
        "guildName": server.map_or_else(
            || t("bot.x2_ih_verif_server_fallback").into_owned(),
            |server| server.name.clone(),
        ),
        "guildIcon": server.and_then(|server| icon_of(server, 128)),
        "title": if is_own { title } else { t(DEFAULT_TITLE).into_owned() },
        "color": if color.is_empty() { BLURPLE } else { color.as_str() },
        "expiresAt": iso_date(&asked.expires_at),
        "level": asked.level.db_value(),
        "turnstileSiteKey": is_captcha.then(captcha::site_key).flatten(),
    });
    Ok(Json(answer).into_response())
}

/// The `LINK` level: the link names the member, the captcha says somebody is there.
pub async fn send_captcha(
    Extension(engine): Extension<AEngine>,
    Path(link): Path<LinkInPath>,
    ip: VisitorIp,
    JsonBody(mut sent): JsonBody,
) -> Result<Response, Failure> {
    const LONGEST_ANSWER: usize = 2048;

    let Some(secret) = captcha::secret() else {
        let why = "api.verify_captcha_not_set";
        return Err(refused(StatusCode::SERVICE_UNAVAILABLE, why));
    };
    let answer = sent["cfToken"].as_str().unwrap_or_default().to_string();
    if answer.is_empty() || length(&answer) > LONGEST_ANSWER {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.verify_captcha_missing",
        ));
    }
    let asked = link.verification(&engine).await?;
    if asked.level != VerificationLevel::Link {
        return Err(refused(StatusCode::NOT_FOUND, "api.verify_session_ended"));
    }
    let ip = ip.0.map(|ip| ip.to_string());
    let is_solved = captcha::is_solved(&secret, &answer, ip.as_deref())
        .await
        .map_err(|error| {
            tracing::error!(%error, "captcha non vérifié");
            refused(StatusCode::INTERNAL_SERVER_ERROR, "api.verify_broken")
        })?;
    if !is_solved {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.verify_captcha_refused",
        ));
    }
    let proof = Proof {
        discord_id: asked.user_id.clone(),
        ip,
        device: described_device(sent["clientInfo"].take()),
        email: None,
        connections: None,
        servers: None,
        account: None,
    };
    let completed = complete(&engine, asked, proof).await?;
    Ok(answered(completed))
}

/// `{ discordToken }`: for who already signed in with Discord.
pub async fn send_token(
    Extension(engine): Extension<AEngine>,
    Path(link): Path<LinkInPath>,
    ip: VisitorIp,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let access_token = sent["discordToken"].as_str().unwrap_or_default();
    if access_token.is_empty() {
        let why = "api.verify_discord_token_missing";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    }
    let asked = link.verification(&engine).await?;
    let ip = ip.0.map(|ip| ip.to_string());
    let Some(proof) = discord_proof::read(access_token, &asked.level, ip).await? else {
        let why = "api.verify_discord_token_invalid";
        return Err(refused(StatusCode::UNAUTHORIZED, why));
    };
    let completed = complete(&engine, asked, proof).await?;
    Ok(answered(completed))
}

fn answered(completed: Completed) -> Response {
    let status = if completed.success {
        StatusCode::OK
    } else {
        StatusCode::BAD_REQUEST
    };
    (status, Json(completed)).into_response()
}

/// What the page says of the device, left out when it isn't a small object.
pub(super) fn described_device(sent: Value) -> Option<Value> {
    const LONGEST: usize = 2000;

    let is_small = sent.is_object() && length(&sent.to_string()) <= LONGEST;
    is_small.then_some(sent)
}
