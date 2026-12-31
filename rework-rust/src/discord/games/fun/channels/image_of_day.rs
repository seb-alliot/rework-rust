//! Each member posts the best picture of their day there, a single one from midnight to
//! midnight on the clock of the server.
//!
//! Nothing is kept: the messages of the day are read again at each picture. A restart loses
//! nothing, and who removes their picture may post another one.
// Bot: imageOfDayService.ts.
use runique::{
    chrono::{DateTime, NaiveDate, Utc},
    prelude::{
        serde_json::{self, Value},
        *,
    },
};

use super::{played::Played, zone_on};
use base_discord::{
    Refusal,
    requests::messages::{self, Page, Posted},
    rights::permissions::MANAGE_MESSAGES,
    server_content::server::{self, Member},
};
use base_writing::format::created_at_of_id;
use discord_shared::{
    checks::failures::Failed, language::said_with, messages::described::AsDescribed,
};

const NOTICE_STAYS: Duration = Duration::from_secs(6);
/// Of a hundred messages. Past them, a second picture may stay.
const MOST_PAGES: usize = 5;

static PICTURE_ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)https?://\S+\.(?:png|jpe?g|gif|webp|avif)(?:\?\S*)?(?:\s|$)")
        .expect("the pattern is valid")
});

pub async fn play(played: &Played<'_>) -> Result<(), Failed> {
    // The staff may tell a theme there, or answer.
    if is_of_staff(played).await? {
        return Ok(());
    }
    let message = played.message;
    let files = message.attachments.iter();
    let files = files.map(|file| file.content_type.as_deref());
    let shown = message.embeds.iter().map(|embed| embed.kind.as_str());
    if !has_picture(&message.content, files, shown) {
        return refuse(played, "fun_image_only").await;
    }
    let zone = zone_on(played.db(), played.guild_id).await?;
    let day_of = |id: &str| -> Option<NaiveDate> {
        let sent_at: DateTime<Utc> = created_at_of_id(id)?.and_utc();
        Some(sent_at.with_timezone(&zone).date_naive())
    };
    if has_another(played, day_of).await {
        return refuse(played, "fun_image_already").await;
    }
    Ok(())
}

async fn refuse(played: &Played<'_>, why: &str) -> Result<(), Failed> {
    played.remove().await;
    let values = [("user", played.user.as_str())];
    let text = said_with(played.lang().await, why, &values);
    played.say_for(NOTICE_STAYS, text).await;
    Ok(())
}

/// Whether the author looks after the messages of the channel.
async fn is_of_staff(played: &Played<'_>) -> Result<bool, Failed> {
    let Some(author) = author_of(played) else {
        return Ok(false);
    };
    let (guild_id, channel_id) = (played.guild_id, played.channel_id.as_str());
    let mut server = server::server(guild_id).await.map_err(Refusal::from)?;
    let is_missing = |server: &server::Server| server.channel(channel_id).is_none();
    if (*server).as_ref().is_some_and(is_missing) {
        // The channel was just opened.
        server = server::read_again(guild_id).await.map_err(Refusal::from)?;
    }
    let server = (*server).as_ref();
    Ok(server.is_some_and(|server| server.allows(channel_id, &author, MANAGE_MESSAGES)))
}

fn author_of(played: &Played<'_>) -> Option<Member> {
    let member = played.message.member.as_ref()?;
    let mut author: Value = member.as_described()?;
    let account = played.message.author.as_described()?;
    author.as_object_mut()?.insert("user".to_string(), account);
    serde_json::from_value(author).ok()
}

/// A file, a direct address, or what Discord shows of one.
fn has_picture<'a>(
    content: &str,
    mut files: impl Iterator<Item = Option<&'a str>>,
    mut shown: impl Iterator<Item = &'a str>,
) -> bool {
    files.any(|kind| kind.is_some_and(|kind| kind.starts_with("image/")))
        || shown.any(|kind| matches!(kind, "image" | "gifv"))
        || PICTURE_ADDRESS.is_match(content)
}

fn is_picture(posted: &Posted) -> bool {
    let files = posted.attachments.iter();
    let files = files.map(|file| file.content_type.as_deref());
    let shown = posted.embeds.iter();
    let shown = shown.filter_map(|embed| embed.get("type").and_then(Value::as_str));
    has_picture(&posted.content, files, shown)
}

/// Whether the author already has a picture there the same day. A channel that can't be
/// read lets the new one stay.
async fn has_another(played: &Played<'_>, day_of: impl Fn(&str) -> Option<NaiveDate>) -> bool {
    let today = day_of(&played.message_id);
    let mut before = played.message_id.clone();
    for _ in 0..MOST_PAGES {
        let page = messages::history(&played.channel_id, 100, Page::Before(&before)).await;
        let page = match page {
            Ok(page) => page,
            Err(error) => {
                tracing::debug!(%error, guild_id = played.guild_id, "images du jour illisibles");
                return false;
            }
        };
        for posted in &page {
            if day_of(&posted.id) != today {
                return false;
            }
            if posted.author.id == played.user_id && is_picture(posted) {
                return true;
            }
        }
        let Some(last) = page.last() else {
            return false;
        };
        before.clone_from(&last.id);
    }
    false
}
