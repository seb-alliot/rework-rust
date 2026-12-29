//! What was said in the channel of a ticket, or of an application, as its member reads it
//! on the site: what the staff writes on Discord, and what they answered from the site.
// Bot: siteTicketService.ts, `readTicketThread`.
use runique::{prelude::*, utils::aliases::ADb};

use super::relayed_messages::SENT_FROM_SITE;
use base_discord::{
    requests::{api::as_bot, messages::Posted},
    server_content::{channels::to_write_in, server::bot_id},
};
use base_discord_people::identities::{of_members, once_each, usual_avatar};
use base_web::response::Failure;

const MOST_MESSAGES: u8 = 50;
const PICTURE: u16 = 64;
/// Before the footer of the messages sent from the site, until the bot lost its emojis.
const OLD_GLOBE: &str = "\u{1f310} ";
/// The kinds of messages someone writes: a text, an answer, a command. Discord writes the
/// others: a pin, a thread opened, a name changed.
const WRITTEN: [u8; 4] = [0, 19, 20, 23];

pub struct SaidOnTicket {
    pub id: String,
    pub author_name: String,
    pub author_avatar: String,
    pub content: String,
    /// In ISO 8601.
    pub created_at: String,
    /// Written by the member of the ticket.
    pub is_own: bool,
}

#[derive(Deserialize)]
struct Read {
    #[serde(rename = "type", default)]
    kind: u8,
    #[serde(flatten)]
    posted: Posted,
}

/// The latest messages of `channel_id`, the oldest first, for the member `owner_id`;
/// `None` for a conversation held elsewhere: in private, on a staff server.
pub async fn read(
    db: &ADb,
    guild_id: &str,
    channel_id: &str,
    owner_id: &str,
) -> Result<Option<Vec<SaidOnTicket>>, Failure> {
    if to_write_in(guild_id, channel_id).await?.is_none() {
        return Ok(None);
    }
    let path = format!("/channels/{channel_id}/messages?limit={MOST_MESSAGES}");
    let (messages, bot_id) = tokio::try_join!(as_bot::<Vec<Read>>(&path), bot_id())?;

    // Each message with who wrote it: the bot posts what the member sends from the site.
    let said: Vec<(&Posted, &str, String)> = messages
        .iter()
        .rev()
        .filter_map(|Read { kind, posted }| {
            let author_id = posted.author.id.as_str();
            if author_id == bot_id {
                return sent_from_site(posted).map(|text| (posted, owner_id, text.to_string()));
            }
            if posted.author.bot || !WRITTEN.contains(kind) {
                return None;
            }
            let content = written(posted);
            (!content.is_empty()).then_some((posted, author_id, content))
        })
        .collect();
    let writers = once_each(said.iter().map(|(_, author_id, _)| *author_id));
    let known = of_members(db, guild_id, &writers, PICTURE).await?;

    let shown = said.into_iter().map(|(posted, author_id, content)| {
        let is_own = author_id == owner_id;
        let (name, picture) = match known.get(author_id) {
            Some(known) => (known.name.clone(), known.avatar_url.clone()),
            // Gone from the server: the message still says who its account was.
            None if posted.author.id == author_id => {
                let author = &posted.author;
                let name = author.global_name.as_ref().unwrap_or(&author.username);
                (name.clone(), None)
            }
            None => (String::new(), None),
        };
        SaidOnTicket {
            id: posted.id.clone(),
            author_name: name,
            author_avatar: picture.unwrap_or_else(|| usual_avatar(author_id)),
            content,
            created_at: posted.timestamp.clone(),
            is_own,
        }
    });
    Ok(Some(shown.collect()))
}

/// The text of a message, else the names of its files.
fn written(posted: &Posted) -> String {
    let content = posted.content.trim();
    if !content.is_empty() {
        return content.to_string();
    }
    let files = posted.attachments.iter();
    let names: Vec<&str> = files.map(|file| file.filename.as_str()).collect();
    names.join(", ")
}

/// What the member wrote on the site, when the bot posted `posted` for them; its other
/// messages speak to the staff.
fn sent_from_site(posted: &Posted) -> Option<&str> {
    // Embeds leave as containers (`patchV2.ts`): the text, a space, then the footer.
    let in_containers = posted.components.iter().find_map(|container| {
        let parts = container["components"].as_array()?;
        let mut texts = parts
            .iter()
            .rev()
            .filter_map(|part| part["content"].as_str());
        let footer = texts.next()?.strip_prefix("-# ")?;
        texts.next().filter(|_| is_footer(footer))
    });
    // The oldest messages are still embeds.
    in_containers.or_else(|| {
        let mut embeds = posted.embeds.iter();
        let embed = embeds.find(|embed| embed["footer"]["text"].as_str().is_some_and(is_footer))?;
        embed["description"].as_str()
    })
}

fn is_footer(text: &str) -> bool {
    text.strip_prefix(OLD_GLOBE).unwrap_or(text) == SENT_FROM_SITE
}
