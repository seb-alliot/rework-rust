//! The cover of the planned event: the picture of the announcement. Discord serves it
//! from its own addresses: the one the staff wrote is never read from here.
// Bot: lotteryService.ts, `lotteryEventCover`; eventCover.ts.
use base64::{Engine, engine::general_purpose::STANDARD};
use runique::prelude::{serde_json::Value, *};

use super::channel_of;
use crate::look;
use base_discord::requests::{api::HTTP, messages};
use entities_games::lottery::Model;

const LONGEST_WAIT: Duration = Duration::from_secs(5);
const LARGEST: u64 = 8 * 1024 * 1024;
/// What Discord takes for a cover.
const KINDS: [&str; 3] = ["image/png", "image/jpeg", "image/gif"];
const DISCORD_HOSTS: [&str; 3] = ["discordapp.com", "discordapp.net", "discord.com"];

const CONTAINER: u64 = 17;
const GALLERY: u64 = 12;

/// The component of a `kind` among `components`.
fn of_kind(components: &[Value], kind: u64) -> Option<&Value> {
    let is_wanted =
        |component: &&Value| component.get("type").and_then(Value::as_u64) == Some(kind);
    components.iter().find(is_wanted)
}

/// Where Discord serves the picture of the announcement.
fn picture_in(components: &[Value]) -> Option<&str> {
    let frame = of_kind(components, CONTAINER)?.get("components")?;
    let gallery = of_kind(frame.as_array()?, GALLERY)?;
    gallery.pointer("/items/0/media/proxy_url")?.as_str()
}

fn is_of_discord(address: &str) -> bool {
    reqwest::Url::parse(address).is_ok_and(|address| {
        let host = address.host_str().unwrap_or_default();
        let is_known = |known: &&str| {
            host.strip_suffix(*known)
                .is_some_and(|before| before.is_empty() || before.ends_with('.'))
        };
        address.scheme() == "https" && DISCORD_HOSTS.iter().any(is_known)
    })
}

/// The picture, as Discord takes one; `None` when it can't be used as a cover.
async fn read(address: &str) -> Option<String> {
    let answer = HTTP.get(address).timeout(LONGEST_WAIT).send().await.ok()?;
    let answer = answer.error_for_status().ok()?;
    if answer.content_length().is_some_and(|size| size > LARGEST) {
        return None;
    }
    let kind = answer.headers().get("content-type")?.to_str().ok()?;
    let kind = KINDS.into_iter().find(|known| kind.starts_with(known))?;
    let picture = STANDARD.encode(answer.bytes().await.ok()?);
    Some(format!("data:{kind};base64,{picture}"))
}

/// The cover of the event of `lottery`; `None` without a picture in its announcement.
pub(super) async fn of(lottery: &Model) -> Option<String> {
    let message_id = lottery.message_id.as_deref()?;
    look::appearance(&lottery.appearance).image_url?;
    let channel = channel_of(lottery).await?;
    let posted = match messages::read(&channel.id, message_id).await {
        Ok(posted) => posted?,
        Err(error) => {
            tracing::warn!(%error, lottery = %lottery.id, "annonce de la loterie illisible");
            return None;
        }
    };
    let address = picture_in(&posted.components).filter(|address| is_of_discord(address))?;
    read(address).await
}
