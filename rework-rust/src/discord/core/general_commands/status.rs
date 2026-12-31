//! `/status`: whether a site answers, and how fast
//! (`apps/bot/src/commands/admin/status.ts`).
use std::{pin::pin, time::Instant};

use reqwest::{Client, Url, redirect::Policy};
use runique::{prelude::*, sea_orm::DerivePartialModel};

use base_database::server_part::ServerPart;
use base_discord::{
    requests::messages::{Message, components::Component},
    server_content::emojis::Emojis,
};
use base_web::outside_addresses::{OnlyPublic, Unreachable, host_of, is_inside};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::{self, PRIMARY},
    sending::calls::CommandCall,
};
use entities_servers::guild;

const PATIENCE: Duration = Duration::from_secs(5);
/// Discord closes a command left three seconds without a word.
const AT_ONCE: Duration = Duration::from_secs(2);
/// As many as a browser follows.
const MOST_REDIRECTIONS: usize = 20;

static HTTP: LazyLock<Client> = LazyLock::new(|| {
    let redirections = Policy::custom(|next| {
        if next.previous().len() > MOST_REDIRECTIONS {
            next.error("too many redirections")
        } else if is_inside(host_of(next.url())) {
            next.error(Unreachable::Internal)
        } else {
            next.follow()
        }
    });
    Client::builder()
        .redirect(redirections)
        .user_agent("Kotbo-Status/1.0")
        // A proxy would find the address itself, unchecked.
        .no_proxy()
        .dns_resolver(OnlyPublic)
        .build()
        .expect("the HTTP client can be built")
});

/// The only channel the server lets the command run in, when it chose one.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct OnlyChannel {
    status_check_channel_id: Option<String>,
}

/// What the site answered.
struct Answered {
    code: u16,
    latency: Duration,
}

/// Why nothing came: the name of its text.
type Silent = &'static str;

pub async fn check(call: &CommandCall) -> Result<(), Failed> {
    let emojis = Emojis::of_discord().await;
    if let Some(channel_id) = other_channel(call).await? {
        let title = said(call.lang, "x1_status_wrong_channel_title");
        let values = [("id", channel_id.as_str())];
        let why = said_with(call.lang, "x1_status_wrong_channel_body", &values);
        let refusal = panels::refusal(&emojis, &title, &why);
        return call.answer_privately(&refusal).await;
    }
    let Some(url) = address_in(call.text("url").unwrap_or_default()) else {
        let title = said(call.lang, "x1_status_bad_url_title");
        let why = said(call.lang, "x1_status_bad_url_body");
        let refusal = panels::refusal(&emojis, &title, &why);
        return call.answer_privately(&refusal).await;
    };

    let host = url.host_str().unwrap_or_default().to_string();
    let mut asked = pin!(ask(url));
    let answered = match tokio::time::timeout(AT_ONCE, &mut asked).await {
        Ok(answered) => answered,
        // Bot: a site slower than three seconds left the command without an answer.
        Err(_) => {
            call.answer_later().await?;
            asked.await
        }
    };
    let message = match &answered {
        Ok(answered) => sheet(call, &emojis, &host, answered),
        Err(why) => {
            let title = said(call.lang, "x1_status_conn_error_title");
            panels::refusal(&emojis, &title, &said(call.lang, why))
        }
    };
    if call.has_begun() {
        call.edit_answer(&message).await
    } else if answered.is_ok() {
        call.answer(&message).await
    } else {
        call.answer_privately(&message).await
    }
}

/// The channel the command is kept to, when this isn't it.
async fn other_channel(call: &CommandCall) -> Result<Option<String>, Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(None);
    };
    let chosen = OnlyChannel::of_server(&call.engine.db, guild_id).await?;
    let chosen = chosen.and_then(|chosen| chosen.status_check_channel_id);
    Ok(chosen.filter(|id| !id.is_empty() && call.channel_ids.first() != Some(id)))
}

/// The address typed, `https` when it doesn't say.
fn address_in(typed: &str) -> Option<Url> {
    let typed = typed.trim();
    // Bot: `httpbin.org` was refused, for it starts with "http".
    let start = typed.get(..8).unwrap_or(typed).to_ascii_lowercase();
    let is_whole = start.starts_with("http://") || start.starts_with("https://");
    let url = if is_whole {
        Url::parse(typed)
    } else {
        Url::parse(&format!("https://{typed}"))
    };
    url.ok()
}

async fn ask(url: Url) -> Result<Answered, Silent> {
    const NOT_REACHED: Silent = "x1_status_connect_fail";

    // Bot: the command also read what only the bot's own machine can reach.
    if is_inside(host_of(&url)) {
        return Err(NOT_REACHED);
    }
    let asked = Instant::now();
    let answer = tokio::time::timeout(PATIENCE, HTTP.get(url).send()).await;
    match answer {
        Ok(Ok(answer)) => Ok(Answered {
            code: answer.status().as_u16(),
            latency: asked.elapsed(),
        }),
        Ok(Err(error)) => {
            tracing::debug!(error = %error.without_url(), "site injoignable");
            Err(NOT_REACHED)
        }
        Err(_) => Err("x1_status_timeout"),
    }
}

fn sheet(call: &CommandCall, emojis: &Emojis, host: &str, answered: &Answered) -> Message {
    let named = |name: &str| said(call.lang, &format!("x1_status_{name}"));
    let code = answered.code;
    let mark = emojis.draw(mark_of(code));
    let label = match code {
        200 => "OK".to_string(),
        201 | 204 | 301 | 302 | 304 | 400 | 401 | 403 | 404 | 429 | 500 | 502 | 503 | 504 => {
            named(&format!("lbl_{code}"))
        }
        _ => named("lbl_unknown"),
    };
    let link = emojis.draw(":link:");
    let clock = emojis.draw(":clock:");
    let latency = answered.latency.as_millis();
    let parts = vec![
        Component::text(format!("### {link} {}", named("title"))),
        Component::separator(true),
        Component::text(format!("{}\n{host}", named("url"))),
        Component::text(format!("{}\n{mark} **{code}** {label}", named("http_code"))),
        Component::text(format!("{}\n{clock} {latency}ms", named("latency"))),
    ];
    Message::components(vec![Component::container(Some(PRIMARY), parts)])
}

fn mark_of(code: u16) -> &'static str {
    match code {
        200..300 => ":success:",
        300..400 => ":info:",
        400..500 => ":warning:",
        _ => ":error:",
    }
}
