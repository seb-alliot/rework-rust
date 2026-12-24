//! Who wrote a message: the name, the avatar and the badge.
use runique::prelude::*;

use super::{
    Conversation,
    api_messages::{ApiMessage, ApiUser},
};
use base::discord::people::identities::image_format;

pub(super) const CDN: &str = "https://cdn.discordapp.com";

/// `UserFlags::VerifiedBot`.
const VERIFIED_BOT: u64 = 1 << 16;

/// The colours of an avatar without its image, as @arcscord picks them.
const BACKGROUNDS: [&str; 6] = [
    "#5865f2", "#3b8066", "#a94c70", "#98601d", "#6955a4", "#337c96",
];

#[derive(Serialize)]
pub struct ShownAuthor {
    pub id: String,
    pub name: String,
    avatar_url: String,
    initial: String,
    background: &'static str,
    pub(super) color: Option<String>,
    is_bot: bool,
    is_verified: bool,
}

impl Conversation {
    /// The author of a message, as they were then when the bot kept it.
    pub fn author_of(&self, message: &ApiMessage) -> ShownAuthor {
        let mut author = author_of(&message.author);
        if let Some(nick) = message
            .member
            .as_ref()
            .and_then(|member| member.nick.clone())
        {
            author.name = nick;
        }
        if let (Some(guild), Some(hash)) = (
            &message.guild_id,
            message
                .member
                .as_ref()
                .and_then(|member| member.avatar.as_ref()),
        ) {
            author.avatar_url = format!(
                "{CDN}/guilds/{guild}/users/{}/avatars/{hash}.{}",
                author.id,
                image_format(hash)
            );
        }
        self.kept(author)
    }

    pub(super) fn kept(&self, mut author: ShownAuthor) -> ShownAuthor {
        if let Some(kept) = self.authors.get(&author.id) {
            if !kept.display_name.is_empty() {
                author.name.clone_from(&kept.display_name);
            }
            if !kept.avatar_url.is_empty() {
                author.avatar_url.clone_from(&kept.avatar_url);
            }
            author.is_bot = kept.bot;
            author.is_verified = kept.verified;
            if kept.color.is_some() {
                author.color.clone_from(&kept.color);
            }
        }
        author.initial = initial(&author.name);
        author
    }
}

/// The name a user shows, before the server's nickname.
pub fn user_name(user: &ApiUser) -> String {
    user.global_name
        .clone()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| user.username.clone())
}

pub(super) fn author_of(user: &ApiUser) -> ShownAuthor {
    let flags = user.public_flags.or(user.flags).unwrap_or(0);
    let name = user_name(user);
    ShownAuthor {
        id: user.id.clone(),
        initial: initial(&name),
        name,
        avatar_url: avatar_of(user),
        background: BACKGROUNDS[avatar_hash(&user.id) % BACKGROUNDS.len()],
        color: None,
        is_bot: user.bot,
        is_verified: flags & VERIFIED_BOT != 0,
    }
}

fn avatar_of(user: &ApiUser) -> String {
    if let Some(hash) = &user.avatar {
        return format!("{CDN}/avatars/{}/{hash}.{}", user.id, image_format(hash));
    }
    let index = match user.discriminator.as_deref() {
        Some(tag) if tag != "0" => tag.parse::<u64>().unwrap_or(0) % 5,
        _ => user.id.parse::<u64>().map_or(0, |id| (id >> 22) % 6),
    };
    format!("{CDN}/embed/avatars/{index}.png")
}

/// As @arcscord picks the colour of an avatar without its image.
fn avatar_hash(id: &str) -> usize {
    id.chars().fold(0u32, |hash, character| {
        hash.wrapping_mul(31).wrapping_add(character as u32)
    }) as usize
}

fn initial(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map_or_else(|| "?".to_string(), |first| first.to_uppercase().collect())
}
